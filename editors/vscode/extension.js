const vscode = require('vscode');
const path = require('path');
const child_process = require('child_process');

let sharedTerminal = null;
let outputChannel = null;
let diagnosticCollection = null;
let lspClient = null;

function getTerminal(cwd) {
  if (sharedTerminal && sharedTerminal.exitStatus === undefined) {
    return sharedTerminal;
  }
  sharedTerminal = vscode.window.createTerminal({ name: 'Pawift', cwd });
  return sharedTerminal;
}

function shellQuote(p) {
  if (process.platform === 'win32') {
    return `"${p.replace(/"/g, '\\"')}"`;
  }
  return `'${p.replace(/'/g, "'\\''")}'`;
}

function getPawiftExe() {
  const cfg = vscode.workspace.getConfiguration('pawift');
  return cfg.get('executablePath', 'pawift') || 'pawift';
}

function workspaceRoot() {
  const folders = vscode.workspace.workspaceFolders;
  if (folders && folders.length > 0) {
    return folders[0].uri.fsPath;
  }
  const editor = vscode.window.activeTextEditor;
  if (editor) {
    return path.dirname(editor.document.uri.fsPath);
  }
  return process.cwd();
}

async function runPawiftCommand(subargs) {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    vscode.window.showWarningMessage('No active Pawift file to run.');
    return;
  }
  if (editor.document.isDirty) {
    await editor.document.save();
  }
  const filePath = editor.document.uri.fsPath;
  const cwd = path.dirname(filePath);
  const exe = getPawiftExe();
  const term = getTerminal(cwd);
  term.show(true);
  term.sendText(`${shellQuote(exe)} ${subargs} ${shellQuote(filePath)}`, true);
}

function lspRange(r) {
  return new vscode.Range(
    new vscode.Position(r.start.line, r.start.character),
    new vscode.Position(r.end.line, r.end.character)
  );
}

function lspSeverity(s) {
  if (s === 1) return vscode.DiagnosticSeverity.Error;
  if (s === 2) return vscode.DiagnosticSeverity.Warning;
  if (s === 3) return vscode.DiagnosticSeverity.Information;
  return vscode.DiagnosticSeverity.Hint;
}

function lspSymbolKind(k) {
  const map = {
    2: vscode.SymbolKind.Module,
    6: vscode.SymbolKind.Method,
    10: vscode.SymbolKind.Enum,
    11: vscode.SymbolKind.Interface,
    12: vscode.SymbolKind.Function,
    13: vscode.SymbolKind.Variable,
    14: vscode.SymbolKind.Constant,
    23: vscode.SymbolKind.Struct,
    26: vscode.SymbolKind.TypeParameter,
  };
  return map[k] || vscode.SymbolKind.Variable;
}

function lspCompletionKind(k) {
  const map = {
    1: vscode.CompletionItemKind.Text,
    3: vscode.CompletionItemKind.Function,
    6: vscode.CompletionItemKind.Variable,
    8: vscode.CompletionItemKind.Interface,
    9: vscode.CompletionItemKind.Module,
    13: vscode.CompletionItemKind.Enum,
    14: vscode.CompletionItemKind.Keyword,
    21: vscode.CompletionItemKind.Constant,
    22: vscode.CompletionItemKind.Struct,
    25: vscode.CompletionItemKind.TypeParameter,
  };
  return map[k] || vscode.CompletionItemKind.Text;
}

class PawiftLspClient {
  constructor(exe) {
    this.exe = exe;
    this.proc = null;
    this.nextId = 1;
    this.pending = new Map();
    this.buffer = Buffer.alloc(0);
    this.initialized = false;
    this.stopping = false;
  }

  log(line) {
    if (outputChannel) {
      outputChannel.appendLine(line);
    }
  }

  ensureStarted() {
    if (this.proc && this.initialized) {
      return Promise.resolve();
    }
    if (this.startPromise) {
      return this.startPromise;
    }
    this.startPromise = this.start().catch((err) => {
      this.startPromise = null;
      this.log(`[server] failed to start: ${err && err.message ? err.message : err}`);
      throw err;
    });
    return this.startPromise;
  }

  async start() {
    this.stopping = false;
    this.initialized = false;
    this.buffer = Buffer.alloc(0);
    this.proc = child_process.spawn(this.exe, ['lsp'], {
      cwd: workspaceRoot(),
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    this.proc.stdout.on('data', (chunk) => this.onData(chunk));
    this.proc.stderr.on('data', (chunk) => {
      this.log(`[server stderr] ${chunk.toString().trimEnd()}`);
    });
    this.proc.on('error', (err) => {
      this.log(`[server] error: ${err.message}`);
      vscode.window.showWarningMessage(
        `Pawift language server failed to start (${this.exe}). Check pawift.executablePath.`
      );
      this.onExit();
    });
    this.proc.on('exit', (code, signal) => {
      this.log(`[server] exited code=${code} signal=${signal}`);
      this.onExit();
    });

    const folders = vscode.workspace.workspaceFolders || [];
    const rootUri = folders.length > 0 ? folders[0].uri.toString() : null;
    const init = await this.request('initialize', {
      processId: process.pid,
      rootUri,
      rootPath: rootUri ? workspaceRoot() : null,
      capabilities: {
        textDocument: {
          synchronization: { didSave: true, dynamicRegistration: false },
          hover: { contentFormat: ['markdown', 'plaintext'] },
          completion: {
            completionItem: { snippetSupport: false },
            contextSupport: true,
          },
          definition: { linkSupport: false },
          documentSymbol: { hierarchicalDocumentSymbolSupport: false },
          formatting: { dynamicRegistration: false },
        },
      },
      workspaceFolders: folders.map((f) => ({ uri: f.uri.toString(), name: f.name })),
    });
    this.serverCapabilities = init && init.capabilities ? init.capabilities : {};
    this.notify('initialized', {});
    this.initialized = true;
    for (const doc of vscode.workspace.textDocuments) {
      if (doc.languageId === 'pawift') {
        this.didOpen(doc);
      }
    }
  }

  onExit() {
    if (this.proc) {
      this.proc = null;
    }
    this.initialized = false;
    this.startPromise = null;
    for (const [, entry] of this.pending) {
      clearTimeout(entry.timer);
      entry.reject(new Error('pawift language server exited'));
    }
    this.pending.clear();
  }

  async stop() {
    this.stopping = true;
    if (!this.proc) return;
    try {
      await this.request('shutdown', null, 1000);
      this.notify('exit', null);
    } catch (_) {
      // ignore shutdown errors
    }
    if (this.proc) {
      try {
        this.proc.kill();
      } catch (_) {
        // ignore
      }
    }
    this.proc = null;
    this.initialized = false;
    this.startPromise = null;
  }

  async restart() {
    await this.stop();
    if (diagnosticCollection) {
      diagnosticCollection.clear();
    }
    await this.ensureStarted();
  }

  send(msg) {
    if (!this.proc || !this.proc.stdin.writable) return false;
    const body = Buffer.from(JSON.stringify(msg), 'utf8');
    const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'utf8');
    this.proc.stdin.write(Buffer.concat([header, body]));
    return true;
  }

  notify(method, params) {
    return this.send({ jsonrpc: '2.0', method, params });
  }

  request(method, params, timeoutMs) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(`LSP request timeout: ${method}`));
        }
      }, timeoutMs || 8000);
      this.pending.set(id, { resolve, reject, timer });
      if (!this.send({ jsonrpc: '2.0', id, method, params })) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(new Error('pawift language server is not running'));
      }
    });
  }

  onData(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      const headerEnd = this.buffer.indexOf('\r\n\r\n');
      if (headerEnd < 0) return;
      const header = this.buffer.slice(0, headerEnd).toString('utf8');
      let length = -1;
      for (const line of header.split('\r\n')) {
        const m = line.match(/^Content-Length:\s*(\d+)/i);
        if (m) length = parseInt(m[1], 10);
      }
      if (length < 0) {
        this.buffer = this.buffer.slice(headerEnd + 4);
        continue;
      }
      const bodyStart = headerEnd + 4;
      if (this.buffer.length < bodyStart + length) return;
      const body = this.buffer.slice(bodyStart, bodyStart + length).toString('utf8');
      this.buffer = this.buffer.slice(bodyStart + length);
      let msg;
      try {
        msg = JSON.parse(body);
      } catch (_) {
        continue;
      }
      this.onMessage(msg);
    }
  }

  onMessage(msg) {
    if (msg.id !== undefined && msg.method === undefined) {
      const entry = this.pending.get(msg.id);
      if (!entry) return;
      this.pending.delete(msg.id);
      clearTimeout(entry.timer);
      if (msg.error) {
        entry.reject(new Error(msg.error.message || 'LSP error'));
      } else {
        entry.resolve(msg.result);
      }
      return;
    }
    if (msg.id !== undefined && msg.method !== undefined) {
      // Server-initiated request: respond with null so the server never blocks.
      this.send({ jsonrpc: '2.0', id: msg.id, result: null });
      return;
    }
    if (msg.method === 'textDocument/publishDiagnostics') {
      this.publishDiagnostics(msg.params);
    }
  }

  publishDiagnostics(params) {
    if (!diagnosticCollection || !params) return;
    let uri;
    try {
      uri = vscode.Uri.parse(params.uri);
    } catch (_) {
      return;
    }
    const items = (params.diagnostics || []).map((d) => {
      const diag = new vscode.Diagnostic(
        lspRange(d.range),
        d.message || '',
        lspSeverity(d.severity)
      );
      if (d.code !== undefined && d.code !== null) diag.code = d.code;
      diag.source = d.source || 'pawift';
      return diag;
    });
    diagnosticCollection.set(uri, items);
  }

  didOpen(doc) {
    if (!this.initialized) return;
    this.notify('textDocument/didOpen', {
      textDocument: {
        uri: doc.uri.toString(),
        languageId: doc.languageId,
        version: doc.version,
        text: doc.getText(),
      },
    });
  }

  didChange(doc) {
    if (!this.initialized) return;
    this.notify('textDocument/didChange', {
      textDocument: { uri: doc.uri.toString(), version: doc.version },
      contentChanges: [{ text: doc.getText() }],
    });
  }

  didSave(doc) {
    if (!this.initialized) return;
    this.notify('textDocument/didSave', {
      textDocument: { uri: doc.uri.toString() },
    });
  }

  didClose(doc) {
    if (!this.initialized) return;
    this.notify('textDocument/didClose', {
      textDocument: { uri: doc.uri.toString() },
    });
    if (diagnosticCollection) {
      diagnosticCollection.delete(doc.uri);
    }
  }
}

async function withClient(fn, fallback) {
  const cfg = vscode.workspace.getConfiguration('pawift');
  if (!cfg.get('lsp.enable', true)) return fallback;
  if (!lspClient) lspClient = new PawiftLspClient(getPawiftExe());
  try {
    await lspClient.ensureStarted();
    return await fn(lspClient);
  } catch (err) {
    return fallback;
  }
}

function activate(context) {
  outputChannel = vscode.window.createOutputChannel('Pawift Language Server');
  diagnosticCollection = vscode.languages.createDiagnosticCollection('pawift');
  context.subscriptions.push(outputChannel, diagnosticCollection);

  const cfg = vscode.workspace.getConfiguration('pawift');
  if (cfg.get('lsp.enable', true)) {
    lspClient = new PawiftLspClient(getPawiftExe());
    lspClient.ensureStarted().catch(() => {});
  }

  context.subscriptions.push(
    vscode.commands.registerCommand('pawift.runFile', () => runPawiftCommand('run')),
    vscode.commands.registerCommand('pawift.buildFile', () => runPawiftCommand('build')),
    vscode.commands.registerCommand('pawift.buildRelease', () =>
      runPawiftCommand('build --release')
    ),
    vscode.commands.registerCommand('pawift.checkFile', () => runPawiftCommand('check')),
    vscode.commands.registerCommand('pawift.restartServer', async () => {
      if (!lspClient) lspClient = new PawiftLspClient(getPawiftExe());
      await lspClient.restart();
      vscode.window.showInformationMessage('Pawift language server restarted.');
    }),
    vscode.commands.registerCommand('pawift.formatDocument', async () => {
      const editor = vscode.window.activeTextEditor;
      if (editor && editor.document.languageId === 'pawift') {
        await vscode.commands.executeCommand('editor.action.formatDocument');
      }
    }),
    vscode.workspace.onDidOpenTextDocument((doc) => {
      if (doc.languageId === 'pawift' && lspClient) {
        lspClient.ensureStarted().then(() => lspClient.didOpen(doc)).catch(() => {});
      }
    }),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.document.languageId === 'pawift' && lspClient) {
        lspClient.didChange(e.document);
      }
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (doc.languageId === 'pawift' && lspClient) {
        lspClient.didSave(doc);
      }
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      if (doc.languageId === 'pawift' && lspClient) {
        lspClient.didClose(doc);
      }
    }),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration('pawift.executablePath') && lspClient) {
        lspClient.exe = getPawiftExe();
        lspClient.restart().catch(() => {});
      }
    }),
    vscode.languages.registerHoverProvider('pawift', {
      provideHover: (doc, pos) =>
        withClient(async (client) => {
          const res = await client.request('textDocument/hover', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !res.contents) return null;
          if (typeof res.contents === 'string') {
            return new vscode.Hover(new vscode.MarkdownString(res.contents));
          }
          const value = res.contents.value || res.contents;
          return new vscode.Hover(new vscode.MarkdownString(String(value)));
        }, null),
    }),
    vscode.languages.registerCompletionItemProvider(
      'pawift',
      {
        provideCompletionItems: (doc, pos) =>
          withClient(async (client) => {
            const res = await client.request('textDocument/completion', {
              textDocument: { uri: doc.uri.toString() },
              position: { line: pos.line, character: pos.character },
              context: { triggerKind: 1 },
            });
            const items = Array.isArray(res) ? res : res && res.items ? res.items : [];
            return items.map((i) => {
              const ci = new vscode.CompletionItem(i.label, lspCompletionKind(i.kind));
              if (i.detail) ci.detail = i.detail;
              return ci;
            });
          }, []),
      },
      '.',
      '@',
      ':'
    ),
    vscode.languages.registerDefinitionProvider('pawift', {
      provideDefinition: (doc, pos) =>
        withClient(async (client) => {
          const res = await client.request('textDocument/definition', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          const locs = Array.isArray(res) ? res : res ? [res] : [];
          return locs
            .filter((l) => l && l.uri && l.range)
            .map((l) => new vscode.Location(vscode.Uri.parse(l.uri), lspRange(l.range)));
        }, []),
    }),
    vscode.languages.registerDocumentSymbolProvider('pawift', {
      provideDocumentSymbols: (doc) =>
        withClient(async (client) => {
          const res = await client.request('textDocument/documentSymbol', {
            textDocument: { uri: doc.uri.toString() },
          });
          if (!Array.isArray(res)) return [];
          return res
            .map((s) => {
              if (s.location) {
                return new vscode.SymbolInformation(
                  s.name,
                  lspSymbolKind(s.kind),
                  '',
                  new vscode.Location(
                    vscode.Uri.parse(s.location.uri),
                    lspRange(s.location.range)
                  )
                );
              }
              return new vscode.DocumentSymbol(
                s.name,
                s.detail || '',
                lspSymbolKind(s.kind),
                lspRange(s.range),
                lspRange(s.selectionRange || s.range)
              );
            })
            .filter(Boolean);
        }, []),
    }),
    vscode.languages.registerDocumentFormattingEditProvider('pawift', {
      provideDocumentFormattingEdits: (doc, options) =>
        withClient(async (client) => {
          const res = await client.request('textDocument/formatting', {
            textDocument: { uri: doc.uri.toString() },
            options: {
              tabSize: options.tabSize || 2,
              insertSpaces: options.insertSpaces !== false,
            },
          });
          if (!Array.isArray(res)) return [];
          return res.map((e) =>
            vscode.TextEdit.replace(lspRange(e.range), e.newText)
          );
        }, []),
    }),
    vscode.window.onDidCloseTerminal((t) => {
      if (t === sharedTerminal) sharedTerminal = null;
    })
  );
}

function deactivate() {
  if (lspClient) {
    lspClient.stop();
    lspClient = null;
  }
}

module.exports = { activate, deactivate };

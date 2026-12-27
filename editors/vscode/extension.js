const vscode = require('vscode');
const path = require('path');

let sharedTerminal = null;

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
  const cfg = vscode.workspace.getConfiguration('pawift');
  const exe = cfg.get('executablePath', 'pawift') || 'pawift';
  const term = getTerminal(cwd);
  term.show(true);
  term.sendText(`${shellQuote(exe)} ${subargs} ${shellQuote(filePath)}`, true);
}

function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand('pawift.runFile', () => runPawiftCommand('run')),
    vscode.commands.registerCommand('pawift.buildFile', () => runPawiftCommand('build')),
    vscode.commands.registerCommand('pawift.buildRelease', () => runPawiftCommand('build --release')),
    vscode.commands.registerCommand('pawift.checkFile', () => runPawiftCommand('check')),
    vscode.window.onDidCloseTerminal((t) => {
      if (t === sharedTerminal) sharedTerminal = null;
    })
  );
}

function deactivate() {}

module.exports = { activate, deactivate };

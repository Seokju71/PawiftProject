use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

struct LspConn {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
}

impl LspConn {
    fn spawn() -> Self {
        let mut child = Command::new(pawift_bin())
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn pawift lsp");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        Self {
            child,
            stdin,
            reader: BufReader::new(stdout),
        }
    }
    fn send(&mut self, body: &str) {
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }
    fn read(&mut self) -> String {
        let mut len: usize = 0;
        loop {
            let mut line = String::new();
            let n = self.reader.read_line(&mut line).expect("read header");
            assert!(n > 0, "unexpected EOF from pawift lsp");
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some(v) = trimmed.strip_prefix("Content-Length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut buf = vec![0u8; len];
        self.reader.read_exact(&mut buf).expect("read body");
        String::from_utf8(buf).expect("utf8 body")
    }
    fn read_until(&mut self, needle: &str) -> String {
        loop {
            let msg = self.read();
            if msg.contains(needle) {
                return msg;
            }
        }
    }
}

#[test]
fn lsp_server_core_workflow() {
    let dir = std::env::temp_dir().join(format!("pawift_lsp_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.sw");
    let src = r#"module main;
import params;

// Helper doc
func helper(x: i32) -> i32 {
  return x + 1;
}
func main() -> i32 {
  let a: i32 = helper(3);
  let bad: i32 = "oops";
  return a;
}
"#;
    fs::write(&file, src).unwrap();
    let uri = format!("file://{}", file.display());

    let mut lsp = LspConn::spawn();
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"processId":null,"rootUri":null,"capabilities":{{}}}}}}"#
    ));
    let init = lsp.read_until("\"id\":1");
    assert!(init.contains("\"hoverProvider\":true"), "init: {init}");
    assert!(init.contains("\"definitionProvider\":true"), "init: {init}");
    assert!(init.contains("\"documentSymbolProvider\":true"), "init: {init}");
    assert!(init.contains("\"documentFormattingProvider\":true"), "init: {init}");
    assert!(init.contains("\"completionProvider\""), "init: {init}");

    lsp.send(r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#);

    let escaped_src = src.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"{uri}","languageId":"pawift","version":1,"text":"{escaped_src}"}}}}}}"#
    ));
    let diag = lsp.read_until("textDocument/publishDiagnostics");
    assert!(diag.contains("\"code\":\"E0403\""), "diag: {diag}");
    assert!(diag.contains("\"line\":9"), "diag range should be line 9: {diag}");

    // Fix the error via didChange and expect diagnostics cleared.
    let fixed = src.replace("let bad: i32 = \"oops\";", "let bad: i32 = 1;");
    let escaped_fixed = fixed.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"{escaped_fixed}"}}]}}}}"#
    ));
    let cleared = lsp.read_until("textDocument/publishDiagnostics");
    assert!(
        cleared.contains("\"diagnostics\":[]"),
        "expected empty diagnostics: {cleared}"
    );

    // Hover on helper call (line 8, char 17).
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":8,"character":17}}}}}}"#
    ));
    let hover = lsp.read_until("\"id\":2");
    assert!(hover.contains("func helper"), "hover: {hover}");
    assert!(hover.contains("Helper doc"), "hover doc: {hover}");

    // Hover on @realtime-free attribute-free token not needed; check completion.
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":8,"character":17}}}}}}"#
    ));
    let comp = lsp.read_until("\"id\":3");
    assert!(comp.contains("\"label\":\"func\""), "completion: {comp}");
    assert!(comp.contains("\"label\":\"@realtime\""), "completion attrs: {comp}");
    assert!(comp.contains("\"label\":\"helper\""), "completion local decls: {comp}");

    // Definition of helper -> line 4 (0-based).
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":4,"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":8,"character":17}}}}}}"#
    ));
    let def = lsp.read_until("\"id\":4");
    assert!(def.contains("\"line\":4"), "definition: {def}");

    // Cross-unit definition of `params` module (line 1, char 8).
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":5,"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":1,"character":8}}}}}}"#
    ));
    let def_mod = lsp.read_until("\"id\":5");
    assert!(def_mod.contains("params.sw"), "cross-unit definition: {def_mod}");

    // Document symbols.
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":6,"method":"textDocument/documentSymbol","params":{{"textDocument":{{"uri":"{uri}"}}}}}}"#
    ));
    let syms = lsp.read_until("\"id\":6");
    assert!(syms.contains("\"name\":\"helper\""), "symbols: {syms}");
    assert!(syms.contains("\"kind\":12"), "symbol kind function: {syms}");

    // Formatting an unformatted buffer.
    let messy = "module main;\nfunc main() -> i32 {\nlet x: i32 = 1;\n   return x;   \n}\n";
    let escaped_messy = messy.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":"{uri}","version":3}},"contentChanges":[{{"text":"{escaped_messy}"}}]}}}}"#
    ));
    let _ = lsp.read_until("textDocument/publishDiagnostics");
    lsp.send(&format!(
        r#"{{"jsonrpc":"2.0","id":7,"method":"textDocument/formatting","params":{{"textDocument":{{"uri":"{uri}"}},"options":{{"tabSize":2,"insertSpaces":true}}}}}}"#
    ));
    let fmt = lsp.read_until("\"id\":7");
    assert!(
        fmt.contains("\\n  let x: i32 = 1;\\n  return x;\\n}\\n"),
        "format edit: {fmt}"
    );

    lsp.send(r#"{"jsonrpc":"2.0","id":8,"method":"shutdown","params":null}"#);
    let shut = lsp.read_until("\"id\":8");
    assert!(shut.contains("\"result\":null"), "shutdown: {shut}");
    lsp.send(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#);
    drop(lsp.stdin);
    let status = lsp.child.wait().expect("wait lsp");
    assert!(status.success(), "lsp exit status: {status:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_fmt_formats_and_is_idempotent() {
    let dir = std::env::temp_dir().join(format!("pawift_fmt_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("messy.sw");
    let original = "module messy;\n\nfunc main() -> i32 {\nlet a: [i32; 2] = [\n1, 2\n];\n  let s: String = \"\"\"\n  keep   \n\"\"\";\nif a[0] == 1 { return 0; }\n  return 1;   \n}\n";
    fs::write(&file, original).unwrap();

    let out = Command::new(pawift_bin())
        .args(["fmt", file.to_str().unwrap()])
        .output()
        .expect("run pawift fmt");
    assert!(
        out.status.success(),
        "fmt failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let formatted = fs::read_to_string(&file).unwrap();
    assert!(
        formatted.contains("  let a: [i32; 2] = [\n    1, 2\n  ];\n"),
        "array indentation:\n{formatted}"
    );
    assert!(
        formatted.contains("  let s: String = \"\"\"\n  keep   \n\"\"\";\n"),
        "triple string must be preserved verbatim:\n{formatted}"
    );
    assert!(
        formatted.contains("  if a[0] == 1 { return 0; }\n  return 1;\n"),
        "block indentation/trailing spaces:\n{formatted}"
    );
    assert!(formatted.ends_with("}\n"));

    let check = Command::new(pawift_bin())
        .args(["fmt", "--check", file.to_str().unwrap()])
        .output()
        .expect("run pawift fmt --check");
    assert!(
        check.status.success(),
        "formatted file failed --check: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_fmt_preserves_bindings_and_syntax() {
    // Formatting a realistic program must not change its compiled behavior.
    let dir = std::env::temp_dir().join(format!("pawift_fmt_compile_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fmt_prog.sw");
    let messy = "module fmt_prog;\nimport test;\nfunc add(a: i32, b: i32) -> i32 {\nlet c: i32 = a + b;\nreturn c;\n}\nfunc main() -> i32 {\ntest.assert_eq_i32(add(2, 3), 5);\nreturn 0;\n}\n";
    fs::write(&file, messy).unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("run formatted program");
    assert!(
        out.status.success(),
        "pre-format run failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let fmt = Command::new(pawift_bin())
        .args(["fmt", file.to_str().unwrap()])
        .output()
        .expect("fmt program");
    assert!(fmt.status.success());
    let run = Command::new(pawift_bin())
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("run formatted program again");
    assert!(
        run.status.success(),
        "post-format run failed:\n{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

use std::env;
use std::fs;
use zed_extension_api::{
    self as zed, Command, Extension, LanguageServerId, Result, Worktree, settings::LspSettings,
};

struct ZlintExtension {}

const LISP_PYTHON_WRAPPER: &str = r#"
import sys
import json
import subprocess
import os
import urllib.parse

zlint_bin = sys.argv[1] if len(sys.argv) > 1 else "zlint"

def log(msg):
    sys.stderr.write(f"[zlint-lsp] {msg}\n")
    sys.stderr.flush()

def read_message():
    line = sys.stdin.readline()
    if not line:
        return None
    if line.startswith("Content-Length:"):
        try:
            length = int(line.split(":")[1].strip())
        except Exception:
            return None
        sys.stdin.readline()
        content = sys.stdin.read(length)
        return json.loads(content)
    return None

def send_message(msg):
    content = json.dumps(msg)
    response = f"Content-Length: {len(content)}\r\n\r\n{content}"
    sys.stdout.write(response)
    sys.stdout.flush()

def lint_file(file_path):
    if not file_path or not os.path.exists(file_path):
        return []
    try:
        result = subprocess.run([zlint_bin, "--format", "json", file_path], capture_output=True, text=True, timeout=10)
        output = result.stdout
    except Exception as e:
        log(f"Error running zlint: {e}")
        return []

    diagnostics = []
    for line in output.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            diag = json.loads(line)
        except Exception:
            continue

        level = diag.get("level", "error")
        severity = 1 if level == "error" else 2
        message = diag.get("message", "Unknown error")
        code = diag.get("code")
        labels = diag.get("labels", [])
        primary = next((l for l in labels if l.get("primary")), labels[0] if labels else None)

        if primary:
            start = primary.get("start", {"line": 1, "column": 1})
            end = primary.get("end", {"line": start["line"], "column": start["column"] + 1})
            rng = {
                "start": {"line": max(0, start["line"] - 1), "character": max(0, start["column"] - 1)},
                "end": {"line": max(0, end["line"] - 1), "character": max(0, end["column"] - 1)}
            }
        else:
            rng = {
                "start": {"line": 0, "character": 0},
                "end": {"line": 0, "character": 0}
            }

        d = {
            "range": rng,
            "severity": severity,
            "source": "zlint",
            "message": message,
        }
        if code:
            d["code"] = code
        diagnostics.append(d)

    return diagnostics

def main():
    log("Python LSP wrapper started")
    while True:
        try:
            msg = read_message()
            if msg is None:
                break

            method = msg.get("method")
            msg_id = msg.get("id")

            if method == "initialize":
                send_message({
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "result": {
                        "capabilities": {
                            "textDocumentSync": 1
                        }
                    }
                })
            elif method == "initialized":
                pass
            elif method in ["textDocument/didOpen", "textDocument/didSave"]:
                params = msg.get("params", {})
                text_document = params.get("textDocument", {})
                uri = text_document.get("uri", "")
                if uri.startswith("file://"):
                    path = urllib.parse.unquote(uri[7:])
                    if os.name == "nt" and path.startswith("/"):
                        path = path[1:]
                    diags = lint_file(path)
                    send_message({
                        "jsonrpc": "2.0",
                        "method": "textDocument/publishDiagnostics",
                        "params": {
                            "uri": uri,
                            "diagnostics": diags
                        }
                    })
            elif method == "shutdown":
                send_message({
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "result": null
                })
            elif method == "exit":
                sys.exit(0)
        except Exception as e:
            log(f"Error in main loop: {e}")

if __name__ == "__main__":
    main()
"#;

impl Extension for ZlintExtension {
    fn new() -> Self {
        Self {}
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;

        let zlint_bin = if let Some(ref binary) = settings.binary {
            if let Some(ref path) = binary.path {
                path.clone()
            } else {
                worktree
                    .which("zlint")
                    .unwrap_or_else(|| "zlint".to_string())
            }
        } else {
            worktree
                .which("zlint")
                .unwrap_or_else(|| "zlint".to_string())
        };

        let python_path = worktree
            .which("python3")
            .or_else(|| worktree.which("python"))
            .ok_or_else(|| {
                "Python 3 is required to run the ZLint language server wrapper.".to_string()
            })?;

        // Write the embedded python wrapper script to a predictable runtime path
        let script_path = format!("{}/.zlint-zed-lsp.py", env::temp_dir().to_string_lossy());
        fs::write(&script_path, LISP_PYTHON_WRAPPER).map_err(|e| e.to_string())?;

        Ok(Command {
            command: python_path,
            args: vec![script_path, zlint_bin],
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);

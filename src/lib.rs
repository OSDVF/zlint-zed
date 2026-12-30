/**
 * zlint-zed  Copyright (C) Ondřej Sabela
 * This program comes with ABSOLUTELY NO WARRANTY; for details type `show w'.
 * This is free software, and you are welcome to redistribute it
 * under certain conditions;
 */
use zed_extension_api::{
    self as zed, Command, Extension, LanguageServerId, Result, Worktree, settings::LspSettings,
};

struct ZlintExtension {}

const INLINE_PYTHON_SCRIPT: &str = r#"
import sys, json, subprocess, os, urllib.parse, tempfile

zlint_bin = sys.argv[1] if len(sys.argv) > 1 else "zlint"
worktree_root = sys.argv[2] if len(sys.argv) > 2 else os.getcwd()

def log(m):
    sys.stderr.write(f"[zlint-lsp] {m}\n")
    sys.stderr.flush()

def read_msg():
    header_line = sys.stdin.buffer.readline()
    if not header_line:
        return None

    content_length = None
    while header_line and header_line != b'\r\n' and header_line != b'\n':
        if header_line.lower().startswith(b'content-length:'):
            try:
                content_length = int(header_line.split(b':')[1].strip())
            except Exception:
                pass
        header_line = sys.stdin.buffer.readline()

    if content_length is None:
        return None

    body = sys.stdin.buffer.read(content_length)
    if len(body) < content_length:
        return None

    try:
        return json.loads(body.decode('utf-8'))
    except Exception as e:
        log(f"JSON parse error: {e}")
        return None

def send_msg(msg):
    c = json.dumps(msg).encode('utf-8')
    response = b'Content-Length: ' + str(len(c)).encode('ascii') + b'\r\n\r\n' + c
    sys.stdout.buffer.write(response)
    sys.stdout.buffer.flush()

def lint_path(p, suppress_unresolved=False):
    if not p or not os.path.exists(p):
        log(f"Path does not exist: {p}")
        return []

    log(f"Running zlint via stdin on {p} with root={worktree_root}")
    try:
        res = subprocess.run(
            [zlint_bin, "--format", "json", "--stdin", worktree_root],
            input=p + "\n",
            cwd=worktree_root,
            capture_output=True,
            text=True,
            timeout=10
        )
        log(f"zlint exited with code {res.returncode}")
        if res.stderr:
            log(f"zlint stderr: {res.stderr}")
        log(f"zlint stdout: {res.stdout}")
    except Exception as e:
        log(f"Err running zlint: {e}")
        return []

    diags = []
    for line in res.stdout.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            diag = json.loads(line)
        except Exception:
            continue

        lvl = diag.get("level", "error")
        sev = 1 if lvl == "error" else 2
        msg = diag.get("message", "Error")
        code = diag.get("code")

        # Suppress unresolved import / symbol errors when linting temporary buffer files
        if suppress_unresolved:
            if code and ("unresolved" in code.lower() or "import" in code.lower()):
                continue
            if "unresolved" in msg.lower() or "failed to resolve" in msg.lower():
                continue

        labels = diag.get("labels", [])
        primary = next((l for l in labels if l.get("primary")), labels[0] if labels else None)

        if primary:
            s, e = primary.get("start", {"line": 1, "column": 1}), primary.get("end", {"line": 1, "column": 2})
            rng = {
                "start": {"line": max(0, s["line"] - 1), "character": max(0, s["column"] - 1)},
                "end": {"line": max(0, e["line"] - 1), "character": max(0, e["column"] - 1)}
            }
        else:
            rng = {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}

        d = {"range": rng, "severity": sev, "source": "zlint", "message": msg}
        if code:
            d["code"] = code
        diags.append(d)

    log(f"Produced {len(diags)} diagnostics for {p}")
    return diags

def lint_content(file_uri, content):
    fd, temp_path = tempfile.mkstemp(suffix=".zig")
    try:
        os.write(fd, content.encode('utf-8'))
        os.close(fd)
        # Suppress unresolved import errors for temporary buffers
        diags = lint_path(temp_path, suppress_unresolved=True)
    finally:
        if os.path.exists(temp_path):
            try:
                os.remove(temp_path)
            except:
                pass
    return diags

while True:
    try:
        msg = read_msg()
        if msg is None:
            break

        m, mid = msg.get("method"), msg.get("id")
        log(f"Received method: {m}")

        if m == "initialize":
            send_msg({"jsonrpc": "2.0", "id": mid, "result": {"capabilities": {"textDocumentSync": 1}}})
        elif m in ["textDocument/didOpen", "textDocument/didSave"]:
            uri = msg.get("params", {}).get("textDocument", {}).get("uri", "")
            if uri.startswith("file://"):
                path = urllib.parse.unquote(uri[7:])
                if os.name == "nt" and path.startswith("/"):
                    path = path[1:]
                # For saved / opened files on disk, we can lint the actual path directly without suppressing unresolved
                diags = lint_path(path, suppress_unresolved=False)
                send_msg({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {
                        "uri": uri,
                        "diagnostics": diags
                    }
                })
        elif m == "textDocument/didChange":
            params = msg.get("params", {})
            uri = params.get("textDocument", {}).get("uri", "")
            changes = params.get("contentChanges", [])
            if uri.startswith("file://") and changes:
                content = changes[0].get("text", "")
                diags = lint_content(uri, content)
                send_msg({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {
                        "uri": uri,
                        "diagnostics": diags
                    }
                })
        elif m == "shutdown":
            send_msg({"jsonrpc": "2.0", "id": mid, "result": null})
        elif m == "exit":
            sys.exit(0)
    except Exception as e:
        log(f"Loop err: {e}")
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

        let worktree_root = worktree.root_path();

        Ok(Command {
            command: python_path,
            args: vec![
                "-c".to_string(),
                INLINE_PYTHON_SCRIPT.to_string(),
                zlint_bin,
                worktree_root,
            ],
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);

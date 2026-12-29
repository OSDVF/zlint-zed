#!/usr/bin/env python3
import sys
import json
import subprocess
import os
import urllib.parse

def log(msg):
    sys.stderr.write(f"[zlint-lsp] {msg}\n")
    sys.stderr.flush()

def read_message():
    line = sys.stdin.readline()
    if not line:
        return None
    if line.startswith("Content-Length:"):
        length = int(line.split(":")[1].strip())
        sys.stdin.readline() # blank line
        content = sys.stdin.read(length)
        return json.loads(content)
    return None

def send_message(msg):
    content = json.dumps(msg)
    response = f"Content-Length: {len(content)}\r\n\r\n{content}"
    sys.stdout.write(response)
    sys.stdout.flush()

def lint_file(file_path, zlint_bin):
    if not file_path or not os.path.exists(file_path):
        return []
    
    cmd = [zlint_bin, "--format", "json", file_path]
    try:
        result = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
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

        # Map zlint diagnostic to LSP diagnostic
        level = diag.get("level", "error")
        severity = 1 if level == "error" else 2
        message = diag.get("message", "Unknown error")
        code = diag.get("code")
        
        labels = diag.get("labels", [])
        primary = next((l for l in labels if l.get("primary")), labels[0] if labels else None)

        if primary:
            start = primary.get("start", {"line": 1, "column": 1})
            end = primary.get("end", {"line": start["line"], "column": start["column"] + 1})
            
            # LSP is 0-indexed, zlint is 1-indexed
            rng = {
                "start": {"line": max(0, start["line"] - 1), "character": max(0, start["column"] - 1)},
                "end": {"line": max(0, end["line"] - 1), "character": max(0, end["column"] - 1)}
            }
        else:
            rng = {
                "start": {"line": 0, "character": 0},
                "end": {"line": 0, "character": 0}
            }

        lsp_diag = {
            "range": rng,
            "severity": severity,
            "source": "zlint",
            "message": message,
        }
        if code:
            lsp_diag["code"] = code

        diagnostics.append(lsp_diag)

    return diagnostics

def main():
    zlint_bin = sys.argv[1] if len(sys.argv) > 1 else "zlint"
    log(f"Starting zlint LSP wrapper with binary: {zlint_bin}")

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
                            "textDocumentSync": 1 # Full sync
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
                    # Handle Windows drive letter if needed
                    if os.name == "nt" and path.startswith("/"):
                        path = path[1:]
                    
                    diags = lint_file(path, zlint_bin)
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
                    "result": None
                })
            elif method == "exit":
                sys.exit(0)

        except Exception as e:
            log(f"Exception in main loop: {e}")

if __name__ == "__main__":
    main()

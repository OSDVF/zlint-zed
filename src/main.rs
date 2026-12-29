use serde::{Deserialize, Serialize};
use std::env;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::Command;

#[derive(Serialize, Deserialize, Debug)]
struct JsonRpcMessage {
    jsonrpc: String,
    id: Option<serde_json::Value>,
    method: Option<String>,
    params: Option<serde_json::Value>,
}

#[derive(Deserialize, Debug)]
struct Loc {
    line: usize,
    column: usize,
}

#[derive(Deserialize, Debug)]
struct Label {
    start: Loc,
    end: Loc,
    #[allow(dead_code)]
    label: Option<String>,
    primary: bool,
}

#[derive(Deserialize, Debug)]
struct ZlintDiagnostic {
    level: String,
    code: Option<String>,
    message: String,
    #[allow(dead_code)]
    help: Option<String>,
    #[allow(dead_code)]
    source_name: Option<String>,
    labels: Option<Vec<Label>>,
}

#[derive(Serialize, Debug)]
struct Position {
    line: usize,
    character: usize,
}

#[derive(Serialize, Debug)]
struct Range {
    start: Position,
    end: Position,
}

#[derive(Serialize, Debug)]
struct Diagnostic {
    range: Range,
    severity: u8,
    source: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

fn log_msg(msg: &str) {
    eprintln!("[zlint-lsp] {}", msg);
}

fn send_message<T: Serialize>(msg: &T) {
    let content = serde_json::to_string(msg).unwrap();
    let response = format!("Content-Length: {}\r\n\r\n{}", content.len(), content);
    let mut stdout = io::stdout();
    let _ = stdout.write_all(response.as_bytes());
    let _ = stdout.flush();
}

fn lint_file(file_path: &str, zlint_bin: &str) -> Vec<Diagnostic> {
    if !Path::new(file_path).exists() {
        return vec![];
    }

    let output = match Command::new(zlint_bin)
        .arg("--format")
        .arg("json")
        .arg(file_path)
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            log_msg(&format!("Failed to execute zlint: {}", e));
            return vec![];
        }
    };

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let mut diagnostics = vec![];

    for line in stdout_str.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let zlint_diag: ZlintDiagnostic = match serde_json::from_str(line) {
            Ok(d) => d,
            Err(_) => continue,
        };

        let severity = if zlint_diag.level == "error" { 1 } else { 2 };
        let primary_label = zlint_diag
            .labels
            .as_ref()
            .and_then(|labels| labels.iter().find(|l| l.primary).or(labels.first()));

        let range = if let Some(label) = primary_label {
            Range {
                start: Position {
                    line: label.start.line.saturating_sub(1),
                    character: label.start.column.saturating_sub(1),
                },
                end: Position {
                    line: label.end.line.saturating_sub(1),
                    character: label.end.column.saturating_sub(1),
                },
            }
        } else {
            Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 0,
                },
            }
        };

        diagnostics.push(Diagnostic {
            range,
            severity,
            source: "zlint".to_string(),
            message: zlint_diag.message,
            code: zlint_diag.code,
        });
    }

    diagnostics
}

fn uri_to_path(uri: &str) -> Option<String> {
    if let Some(path_str) = uri.strip_prefix("file://") {
        let decoded = urlencoding_decode(path_str);
        #[cfg(windows)]
        {
            if decoded.starts_with('/') && decoded.chars().nth(2) == Some(':') {
                return Some(decoded[1..].to_string());
            }
        }
        Some(decoded)
    } else {
        None
    }
}

fn urlencoding_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let zlint_bin = if args.len() > 1 { &args[1] } else { "zlint" };
    log_msg(&format!(
        "Starting Rust ZLint LSP server using binary: {}",
        zlint_bin
    ));

    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        let mut header_line = String::new();
        if reader.read_line(&mut header_line).unwrap_or(0) == 0 {
            break;
        }

        if header_line.starts_with("Content-Length:") {
            let len_str = header_line["Content-Length:".len()..].trim();
            let content_len: usize = match len_str.parse() {
                Ok(n) => n,
                Err(_) => continue,
            };

            // Read blank line
            let mut blank = String::new();
            let _ = reader.read_line(&mut blank);

            let mut content_buf = vec![0u8; content_len];
            if io::Read::read_exact(&mut reader, &mut content_buf).is_err() {
                break;
            }

            let content_str = String::from_utf8_lossy(&content_buf);
            let rpc: JsonRpcMessage = match serde_json::from_str(&content_str) {
                Ok(r) => r,
                Err(e) => {
                    log_msg(&format!("Failed to parse JSON-RPC: {}", e));
                    continue;
                }
            };

            let method = rpc.method.as_deref().unwrap_or("");
            let msg_id = rpc.id;

            match method {
                "initialize" => {
                    let response = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": msg_id,
                        "result": {
                            "capabilities": {
                                "textDocumentSync": 1
                            }
                        }
                    });
                    send_message(&response);
                }
                "initialized" => {}
                "textDocument/didOpen" | "textDocument/didSave" => {
                    if let Some(params) = rpc.params {
                        if let Some(text_document) = params.get("textDocument") {
                            if let Some(uri) = text_document.get("uri").and_then(|u| u.as_str()) {
                                if let Some(path) = uri_to_path(uri) {
                                    let diags = lint_file(&path, zlint_bin);
                                    let notification = serde_json::json!({
                                        "jsonrpc": "2.0",
                                        "method": "textDocument/publishDiagnostics",
                                        "params": {
                                            "uri": uri,
                                            "diagnostics": diags
                                        }
                                    });
                                    send_message(&notification);
                                }
                            }
                        }
                    }
                }
                "shutdown" => {
                    let response = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": msg_id,
                        "result": null
                    });
                    send_message(&response);
                }
                "exit" => {
                    break;
                }
                _ => {
                    if let Some(id) = msg_id {
                        let response = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {
                                "code": -32601,
                                "message": "Method not found"
                            }
                        });
                        send_message(&response);
                    }
                }
            }
        }
    }
}

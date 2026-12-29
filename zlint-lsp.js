#!/usr/bin/env node
const readline = require('readline');
const { spawn } = require('child_process');
const path = require('path');
const url = require('url');

const zlintBin = process.argv[2] || 'zlint';

function log(msg) {
    process.stderr.write(`[zlint-lsp] ${msg}\n`);
}

let buffer = Buffer.alloc(0);
let contentLength = -1;

process.stdin.on('data', (chunk) => {
    buffer = Buffer.concat([buffer, chunk]);
    processBuffer();
});

function processBuffer() {
    while (true) {
        if (contentLength === -1) {
            const headerEndIndex = buffer.indexOf('\r\n\r\n');
            if (headerEndIndex === -1) break;

            const headerStr = buffer.subarray(0, headerEndIndex).toString('utf8');
            const match = headerStr.match(/Content-Length:\s*(\d+)/i);
            if (match) {
                contentLength = parseInt(match[1], 10);
            }
            buffer = buffer.subarray(headerEndIndex + 4);
        }

        if (contentLength !== -1) {
            if (buffer.length < contentLength) break;

            const contentStr = buffer.subarray(0, contentLength).toString('utf8');
            buffer = buffer.subarray(contentLength);
            contentLength = -1;

            try {
                const msg = JSON.parse(contentStr);
                handleMessage(msg);
            } catch (e) {
                log(`Failed to parse JSON-RPC message: ${e}`);
            }
        } else {
            break;
        }
    }
}

function sendMessage(msg) {
    const content = JSON.stringify(msg);
    const response = `Content-Length: ${Buffer.byteLength(content, 'utf8')}\r\n\r\n${content}`;
    process.stdout.write(response);
}

function handleMessage(msg) {
    const { id, method, params } = msg;

    if (method === 'initialize') {
        sendMessage({
            jsonrpc: '2.0',
            id: id,
            result: {
                capabilities: {
                    textDocumentSync: 1 // Full document sync
                }
            }
        });
    } else if (method === 'initialized') {
        // Ready
    } else if (method === 'textDocument/didOpen' || method === 'textDocument/didSave') {
        const uri = params?.textDocument?.uri;
        if (uri && uri.startsWith('file://')) {
            const filePath = url.fileURLToPath(uri);
            lintAndPublish(uri, filePath);
        }
    } else if (method === 'shutdown') {
        sendMessage({
            jsonrpc: '2.0',
            id: id,
            result: null
        });
    } else if (method === 'exit') {
        process.exit(0);
    } else if (id !== undefined) {
        sendMessage({
            jsonrpc: '2.0',
            id: id,
            error: { code: -32601, message: 'Method not found' }
        });
    }
}

function lintAndPublish(uri, filePath) {
    const child = spawn(zlintBin, ['--format', 'json', filePath], {
        stdio: ['ignore', 'pipe', 'pipe']
    });

    let stdout = '';
    child.stdout.on('data', (data) => {
        stdout += data.toString('utf8');
    });

    child.on('close', (code) => {
        const diagnostics = [];
        const lines = stdout.split('\n');

        for (const line of lines) {
            const trimmed = line.trim();
            if (!trimmed) continue;

            try {
                const diag = JSON.parse(trimmed);
                const level = diag.level || 'error';
                const severity = level === 'error' ? 1 : 2; // 1: Error, 2: Warning
                const message = diag.message || 'Unknown lint error';
                const codeVal = diag.code || undefined;

                const labels = diag.labels || [];
                const primary = labels.find(l => l.primary) || labels[0];

                let range = {
                    start: { line: 0, character: 0 },
                    end: { line: 0, character: 0 }
                };

                if (primary && primary.start && primary.end) {
                    range = {
                        start: {
                            line: Math.max(0, primary.start.line - 1),
                            character: Math.max(0, primary.start.column - 1)
                        },
                        end: {
                            line: Math.max(0, primary.end.line - 1),
                            character: Math.max(0, primary.end.column - 1)
                        }
                    };
                }

                const d = {
                    range,
                    severity,
                    source: 'zlint',
                    message
                };
                if (codeVal) d.code = codeVal;
                diagnostics.push(d);
            } catch (e) {
                // Ignore parse errors for non-json lines
            }
        }

        sendMessage({
            jsonrpc: '2.0',
            method: 'textDocument/publishDiagnostics',
            params: {
                uri: uri,
                diagnostics: diagnostics
            }
        });
    });
}

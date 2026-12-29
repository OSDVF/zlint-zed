# ZLint Extension for Zed

[ZLint](https://github.com/DonIsaac/zlint) is an opinionated linter for the Zig programming language, designed with custom semantic analysis and fast performance.

This Zed extension integrates ZLint into the [Zed code editor](https://zed.dev) using a pure Rust LSP wrapper.

## Installation

1. Install `zlint` on your system:
   - **macOS / Linux**:
     ```sh
     curl -fsSL https://raw.githubusercontent.com/DonIsaac/zlint/refs/heads/main/tasks/install.sh | bash
     ```
   - **Windows**:
     ```ps1
     Invoke-WebRequest -Uri "https://raw.githubusercontent.com/DonIsaac/zlint/refs/heads/main/tasks/install.ps1" | Invoke-Expression
     ```

2. Build and install the Rust LSP wrapper (`zlint-lsp`):
   ```sh
   cargo install --path .
   ```
   *(This compiles and installs `zlint-lsp` onto your `$PATH` so Zed can launch it as a language server).*

## Configuration

You can configure ZLint in your Zed `settings.json`:

```json
{
  "lsp": {
    "zlint": {
      "binary": {
        "path": "zlint",
        "arguments": []
      }
    }
  }
}
```

### Project Configuration (`zlint.json`)

Create a `zlint.json` file in your project root (same directory as `build.zig`) to configure rules:

```json
{
  "rules": {
    "unsafe-undefined": "error",
    "homeless-try": "warn"
  }
}
```

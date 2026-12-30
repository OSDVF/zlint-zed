# ZLint Extension for Zed

[ZLint](https://github.com/DonIsaac/zlint) is an opinionated linter for the Zig programming language.

This Zed extension integrates ZLint into the [Zed code editor](https://zed.dev).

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

2. Install the extension in Zed.
> TODO now the extension is not ready to be published, but you can use it as dev extension
- Open Extensions page in Zed
- Click `Install Dev Extension` button at the top right corner of the page
- Select the folder with this cloned repo
- Zed will compile the extension for you
- Restart all language servers in Zed

### Project Configuration (`zlint.json`)

Create a `zlint.json` file in your project root (same directory as `build.zig`):

```json
{
  "rules": {
    "unsafe-undefined": "error",
    "homeless-try": "warn"
  }
}
```

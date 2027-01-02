# ClockVerilog language server

**English** · [繁體中文](lsp.zh-TW.md) · [Compiler checks](analysis.en.md)

## Install the two executables

From `Rust/`, use Rust 1.75 or later, Cargo and a system linker. The compiler and server both use the Rust standard library. The editor launches the server over standard input and output. No background service, synthesis tool, Python runtime or network connection is required for editing.

```sh
cargo build --locked --offline --release --bins
export PATH="$PWD/target/release:$PATH"
clockverilog --version
clockverilog tutorial/pip_width.cv --check
```

This PATH change lasts for the current shell. Launch your editor from it or put the two programs in a directory on the editor's PATH. On Windows the binaries are `clockverilog.exe` and `clockverilog-lsp.exe`. To build just the command-line compiler, add `--bin clockverilog` in place of `--bins`. Plain `cargo run` continues to select the compiler.

## Neovim 0.11 and LazyVim

The [complete configuration](../editors/neovim.lua) registers `.cv`, configures the built-in LSP client and starts the server when a matching buffer opens. For a first trial from `Rust/`, run the following command with the PATH set above.

```sh
nvim -u ./editors/neovim.lua tutorial/pip_width.cv
```

To use it permanently, copy the contents into your Neovim configuration or load the file from your `init.lua`. For LazyVim, put the configuration in `lua/config/options.lua` before opening a design. Avoid starting a second client with another plugin. Keep file type detection enabled. This setup claims the `.cv` extension. Adjust it if you also edit other files with that extension.

1. Run `:set filetype?` and expect `clockverilog`. Run `:checkhealth vim.lsp` to inspect the client. If startup fails, check `:echo exepath('clockverilog-lsp')`.
2. Open [pip_width.cv](../tutorial/pip_width.cv). Press `K` on the `pip` in the assignment to `wide.d`. The hover shows one internal stage. The conditional assignment to `held.d` triggers `W_PIP_ENABLE`.
3. Change only the right side of the wide assignment to `pip((a+b)+c,1)`. Before saving, inspect `PIP_WIDTH`. Undo and confirm that it disappears. Use `:lua vim.diagnostic.open_float()` to see the diagnostic at the cursor.
4. In [top.cv](../showcase/top.cv), put the cursor on the module name `leaf`. Run `:lua vim.lsp.buf.definition()` to open the declaration in [leaf.cv](../showcase/leaf.cv). Run `:lua vim.lsp.buf.references()` on an input name to find its local uses.

## Other editors and options

Configure an LSP client with file pattern `*.cv`, language identifier `clockverilog`, command `clockverilog-lsp`, argument `--stdio` and full document synchronization. The server expects JSON-RPC with a byte-counted Content-Length header. Running the executable at a terminal waits for protocol messages.

Use the same numeric arguments as the build, for example `clockverilog-lsp --stdio -s 3 -f 32 -i 32 -d 3 -l 32`. In the Lua command list, put each option and value in a separate string. Changes take effect after a client restart. The minimum `-s` also controls omitted taps. An editor configured with a different value can analyze different latency.

| Feature | Current behavior |
|---|---|
| Diagnostics | The CLI and server use the same Rust analysis. The server sends document versions, UTF-16 positions, related locations and help. Errors precede warnings, and load estimates come last. |
| Hover | Successful analyses expose symbol roles, widths, domains, tap number, group, pipeline cuts, selected reset guards and direct transfer conditions. Incomplete source can limit semantic details. |
| Navigation | Module definitions in loaded files and local signal definitions and uses. Results are scoped by module. Document symbols include ports, declarations, states and instances. |
| Completion | After a register dot, suggest d or q in recognized write or read contexts. Suggest group after an explicit sync argument. Incomplete syntax can limit context. No automatic CDC permission or new stage is inserted. |
| Highlighting | Full semantic tokens distinguish declarations, reads, writes, method names and keywords. Colors depend on the client. |

## File discovery and limits

An open document is the root of an analysis. The server follows instances to unambiguous modules in other open buffers and nearby `.cv` files. Unsaved text overrides the same file on disk. Automatic directory discovery uses local Unix-style file URIs, scans up to 1,024 directory entries and considers regular sibling files up to 2,000,000 bytes. Keep module names unique. Open dependencies from other directories explicitly. A child error can appear at the parent instance with a related child location.

The initial release rebuilds snapshots of open roots on open, change, save and close. It ignores stale versions. Queries reuse those snapshots. External disk edits require a refresh. There is no project-wide index, filesystem watcher, persistent cache, rename or formatter. Keep the semantic parentheses inside `pip`. Build whole projects with the CLI and the exact file list. The LSP never writes RTL or timing files.

## Verify the editor integration

Run from `Rust/`. The first test uses Python 3 and the built Rust server. The second requires Neovim 0.11+ and uses the debug binary. Both tests send unsaved edits. The source file stays unchanged.

```sh
python3 scripts/verify_lsp.py
PATH="$PWD/target/debug:$PATH" nvim --headless -u NONE -i NONE -n -l tests/neovim.lua
```

The [protocol test](../scripts/verify_lsp.py) covers UTF-16 positions after Chinese text and emoji, CRLF, unsaved versions, dependency lookup and editor requests. The [Neovim test](../tests/neovim.lua) enables file type detection explicitly for the empty configuration, checks client attachment, inspects a pipeline hover and requires a live width error.

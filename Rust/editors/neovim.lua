-- Neovim 0.11 or later. Put clockverilog-lsp on PATH first.
vim.filetype.add({ extension = { cv = "clockverilog" } })
vim.lsp.config("clockverilog", {
  cmd = { "clockverilog-lsp", "--stdio" },
  filetypes = { "clockverilog" },
  root_markers = { "Cargo.toml", ".git" },
})
vim.lsp.enable("clockverilog")

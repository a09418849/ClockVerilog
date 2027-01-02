-- Run from Rust/ with clockverilog-lsp on PATH. No changes are saved.
vim.cmd("filetype on")
dofile("editors/neovim.lua")
vim.cmd("edit tutorial/pip_width.cv")
assert(vim.bo.filetype == "clockverilog", vim.bo.filetype)
assert(vim.wait(6000,function() return #vim.diagnostic.get(0)>0 end,50),"missing diagnostic")
local issues=vim.diagnostic.get(0)
assert(issues[1].code=="W_PIP_ENABLE",vim.inspect(issues))
local client=vim.lsp.get_clients({name="clockverilog",bufnr=0})[1]
assert(client and client.initialized)
local req=vim.lsp.util.make_position_params(0,"utf-16")
local line = vim.fn.search("wide[.]d = pip", "nw") - 1
assert(line>=0)
req.position={line=line,character=14}
local hover=client:request_sync("textDocument/hover",req,3000,0)
assert(hover.result.contents.value:find("internal stages"), vim.inspect(hover))
vim.api.nvim_buf_set_lines(0,line,line+1,false,{"    wide.d = pip((a+b)+c,1);"})
assert(vim.wait(5000,function() for _,v in ipairs(vim.diagnostic.get(0)) do if v.code=="PIP_WIDTH" then return true end end end,50))
print("PASS Neovim file type, stdio, hover, diagnostics and unsaved edit")
client:stop()

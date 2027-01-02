"""Stdio protocol tests with real unsaved documents. Run from Rust/."""
import json
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
subprocess.run(["cargo", "build", "--locked", "--offline"], cwd=root, check=True, timeout=120)
binary = root / "target/debug/clockverilog-lsp"
sequence = []
def msg(method, params=None, request=False):
    packet = {"method": method, "params": params or {}, "jsonrpc": "2.0"}
    if request:
        packet["id"] = method.split("/")[-1] + str(len(sequence))
    data = json.dumps(packet, ensure_ascii=len(sequence) % 2 == 1).encode()
    sequence.append(f"Content-Length: {len(data)}\r\n\r\n".encode() + data)

def run():
    proc = subprocess.run([binary, "--stdio"], input=b"".join(sequence), capture_output=True, check=True, timeout=20)
    packets = []
    data = proc.stdout
    while data:
        head, data = data.split(b"\r\n\r\n", 1)
        n = int(head.split(b":")[1])
        packets.append(json.loads(data[:n]))
        data = data[n:]
    return packets

with tempfile.TemporaryDirectory(prefix="cv 設計 ") as tmp:
    msg("initialize", request=True)
    msg("initialized")
    uri = (Path(tmp) / "top.cv").as_uri()
    leaf = Path(tmp) / "leaf.cv"
    leaf.write_text((root/"showcase/leaf.cv").read_text())
    source = (root/"showcase/top.cv").read_text().replace("    leaf gp12", "    /* 繁體😀 */ leaf gp12").replace("\n", "\r\n")
    def change(text, v):
        msg("textDocument/didChange", {"textDocument":{"uri":uri,"version":v},"contentChanges":[{"text":text}]})
    def ask(action, text, needle, delta=0):
        prefix = text[:text.index(needle)+delta]
        pos = {"line":prefix.count("\n"),"character":len(prefix.split("\n")[-1].encode("utf-16-le"))//2}
        msg("textDocument/"+action, {"textDocument":{"uri":uri},"position":pos,"context":{"includeDeclaration":True}}, True)
    msg("textDocument/didOpen", {"textDocument":{"uri":uri,"version":1,"text":source}})
    ask("definition", source, "leaf")
    ask("hover", source, "sync")
    ask("completion", source, "group")
    ask("documentSymbol", source, "module")
    ask("semanticTokens/full", source, "module")
    ask("references", source, "rst;")
    bad = source.replace("rst.sync(3)", "rst.sync(1)",1)
    change(bad, 2)
    change(source, 1)  # discard stale updates
    good = (root/"examples/pipeline.cv").read_text()
    change(good, 3)
    ask("hover", good, "pip(")
    ask("completion", good, "y1.d",3)
    changed = good.replace("a*d","y1.q*d")
    change(changed,4)
    ask("completion",changed,"y1.q*d",3)
    broken="module m(inclk clk;); /* 繁中😀 */ @ endmodule"
    change(broken,5)
    change(good,6)
    msg("textDocument/didClose", {"textDocument":{"uri":uri}})
    msg("shutdown", request=True)
    msg("exit")
    packets = run()
    diag = [p["params"] for p in packets if "params" in p]
    assert [d["version"] for d in diag] == [1,2,3,4,5,6,6], diag
    assert all(d["severity"] != 1 for d in diag[0]["diagnostics"])
    assert any(d["severity"] == 1 for d in diag[1]["diagnostics"])
    assert diag[4]["diagnostics"][0]["range"]["start"]["character"] == len(broken.split("@")[0].encode("utf-16-le"))//2, diag[4]
    assert not diag[-1]["diagnostics"] and not diag[-2]["diagnostics"]
    res = [p["result"] for p in packets if "id" in p]
    assert res[0]["capabilities"]["positionEncoding"]=="utf-16"
    assert res[1][0]["uri"]==leaf.as_uri(), res[1]
    assert "tap 3" in res[2]["contents"]["value"] and "gp12" in res[2]["contents"]["value"]
    assert res[3][0]["label"]=="group" and res[4] and len(res[5]["data"])%5==0
    assert len(res[6])==3, res[6]
    assert "internal stages" in res[7]["contents"]["value"]
    assert res[8][0]["label"]=="d" and res[9][0]["label"]=="q", res[8:]
    assert res[10] is None
    print("PASS LSP stdio, versioned buffers, sibling module, UTF-16, hover, references, completion and tokens")

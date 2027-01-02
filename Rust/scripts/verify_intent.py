"""Fail on missing completion, bad counts, unknown data, timeout or compiler error."""
from pathlib import Path
import subprocess
import tempfile
import re

root = Path(__file__).resolve().parents[1]
binary = root/"target/debug/clockverilog"
def run(*args):
    p = subprocess.run(args, cwd=root, capture_output=True, text=True, timeout=120 if args[0] == "cargo" else 30)
    if p.returncode or re.search(r"(?i)timeout|fatal|^error",p.stdout,re.M):
        raise RuntimeError(f"{args}\n{p.stdout}\n{p.stderr}")
    return p.stdout

run("cargo","build","--locked","--offline")
with tempfile.TemporaryDirectory() as tmp:
    rtl = Path(tmp)/"out.v"
    sim = Path(tmp)/"sim"
    def test(design,top,pattern,*flags):
        run(binary, "tutorial/"+design+".cv", "--source-comments", "-o",rtl)
        if "// cv input 1 line " not in rtl.read_text():
            raise AssertionError("missing source comments")
        run("iverilog","-g2012","-s",top,*flags,"-o",sim,rtl,"tests/"+design+".sv")
        report=run("vvp","-n",sim).strip()
        report=re.sub(r"\n[^\n]*: \$finish called at [^\n]*$", "", report)
        if not re.fullmatch(pattern,report):
            raise AssertionError((design,report))
        print(report)
    test("pip_width","tb","PASS pairs=65536 carry=32640 stalls=13107 errors=0")
    for w,r in ((7,27),(27,7),(7,11)):
        test("prefetch_fifo","tb",rf"PASS width=8 W/R={w}/{r} capacity=17 tx=512 rx=512 stalls=[1-9]\d*",
             "-Ptb.A="+str(w),"-Ptb.B="+str(r))
    test("bit_window","jpeg_tb",r"PASS cycles=20000 valid=[1-9]\d* partial=[1-9]\d* offsets=64 pops=33")

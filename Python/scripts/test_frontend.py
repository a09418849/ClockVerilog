#!/usr/bin/env python3
"""No EDA or third-party dependency: execute compiler tests and all examples."""
import argparse,json,pathlib,subprocess,sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"src"))
from clockverilog import compile_source
from sdcgen import build
p=argparse.ArgumentParser();p.add_argument("--write",action="store_true",help="Regenerate checked-in Verilog/SDC/JSON")
a=p.parse_args()
for test in sorted((ROOT/"tests").glob("test_*.py")):
    subprocess.run([sys.executable,str(test)],cwd=ROOT,check=True)
out=ROOT/"generated";out.mkdir(exist_ok=True)
count=0
for file in sorted((ROOT/"examples").glob("*.cv")):
    rtl,m,w=compile_source(file.read_text(),3)
    files={"v":rtl,"json":json.dumps(m,indent=2)+"\n","sdc":build(m)}
    for ext,value in files.items():
        f=out/(file.stem+"."+ext)
        if a.write:f.write_text(value)
        else:assert f.read_text()==value,"stale generated output: "+str(f)
    count+=1
    print("PASS",file.name,"generated Verilog, SDC and manifest")
print(f"PASS: {count} examples and all compiler regressions")

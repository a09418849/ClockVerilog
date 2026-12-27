"""Run after verify.py and verify_controls.py. Check both translations against fresh RTL."""
from pathlib import Path
import re
from textwrap import dedent

from verify import BIN, ROOT, BUILD, run


def main():
    directory = BUILD / "controls"
    directory.mkdir(parents=True, exist_ok=True)
    bank = ROOT / "tutorial/bank32.cv"
    rtl = directory / "bank32.v"
    messages = run([BIN, bank, "-o", rtl, "--json", directory / "bank32.json",
                    "--sdc", directory / "bank32.sdc"])
    if "W_ARRAY_FANOUT" not in messages or rtl.read_text().count("[31:0] <= 32'd0;") != 32:
        raise AssertionError("expected all 32 words to be cleared and a fanout warning")
    run(["yosys", "-p", "read_json bank32.json; hierarchy -check -top bank32; "
         "synth -top bank32; check -assert"], cwd=directory, log=directory / "bank32.log")

    for source in (ROOT / "examples").glob("*.cv"):
        fresh = BUILD / "rtl" / source.with_suffix(".v").name
        if fresh.read_bytes() != (ROOT / "generated" / fresh.name).read_bytes():
            raise AssertionError(f"stale RTL for {source}")
    for name in ("controls.v", "bank32.v"):
        if (directory / name).read_bytes() != (ROOT / "tutorial" / name).read_bytes():
            raise AssertionError(f"stale tutorial output for {name}")
    for suffix, language in (("", "en"), (".zh-TW", "zh-TW")):
        readme = (ROOT / f"README{suffix}.md").read_text()
        sources = ["examples/quickstart.cv", "examples/onehot.cv", "tutorial/controls.cv"]
        if re.findall(r"```verilog\n(.*?)```", readme, re.S) != [(ROOT / f).read_text() for f in sources]:
            raise AssertionError(f"stale README in {language}")
        manual = (ROOT / f"docs/language.{language}.md").read_text()
        excerpts = re.findall(r"\]\(\.\./([\w./]+)#L(\d+)-L(\d+)\)\n\n~~~verilog\n(.*?)\n~~~", manual, re.S)
        if not excerpts or len(excerpts) != manual.count("~~~verilog"):
            raise AssertionError(f"unlinked code block in {language}")
        for path, first, last, snippet in excerpts:
            lines = (ROOT / path).read_text().splitlines()[int(first)-1:int(last)]
            if dedent("\n".join(lines)) != snippet:
                raise AssertionError(f"stale {language} excerpt from {path}:{first}-{last}")
        print(f"PASS {language} README and {len(excerpts)} language excerpts")


if __name__ == "__main__":
    main()

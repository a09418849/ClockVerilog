"""Run after verify.py and verify_controls.py. Check both translations against fresh RTL."""
from pathlib import Path
import re
import json
import sys
from textwrap import dedent

from verify import BIN, ROOT, BUILD, run, simulate


def verify_timing_examples():
    directory = BUILD / "guide"
    directory.mkdir(parents=True, exist_ok=True)
    for source, test, expected in (
        ("tutorial/request_slot.cv", "request_slot", "PASS request_slot accepted=512 retired=512"),
        ("examples/reset_modes.cv", "reset_edges", "PASS reset_edges stopped pulse, assertion and release"),
    ):
        rtl = directory / Path(source).with_suffix(".v").name
        run([BIN, ROOT / source, "-o", rtl])
        _, trace = simulate(test, "tb_" + test, rtl, ROOT / f"tests/tb_{test}.v",
                            directory=directory, flags=("-g2012",))
        if expected not in trace.splitlines():
            raise AssertionError(f"missing completion record for {test}")
        print(expected)


def main():
    verify_timing_examples()
    directory = BUILD / "controls"
    directory.mkdir(parents=True, exist_ok=True)
    bank = ROOT / "tutorial/bank32.cv"
    rtl = directory / "bank32.v"
    mapped = "--with-yosys" in sys.argv
    messages = run([BIN, bank, "-f", "1024", "-o", rtl, "--json" if mapped else "--manifest", directory / "bank32.json",
                    "--sdc", directory / "bank32.sdc"])
    if "W_ARRAY_FANOUT" not in messages or rtl.read_text().count("[31:0] <= 32'd0;") != 32:
        raise AssertionError("expected all 32 words to be cleared and a fanout warning")
    if mapped: run(["yosys", "-p", "read_json bank32.json; hierarchy -check -top bank32; "
         "synth -top bank32; check -assert"], cwd=directory, log=directory / "bank32.log")

    for source in (ROOT / "examples").glob("*.cv"):
        fresh = BUILD / "rtl" / source.with_suffix(".v").name
        if fresh.read_bytes() != (ROOT / "generated" / fresh.name).read_bytes():
            raise AssertionError(f"stale RTL for {source}")
    for name in ("controls.v", "bank32.v"):
        if (directory / name).read_bytes() != (ROOT / "tutorial" / name).read_bytes():
            raise AssertionError(f"stale tutorial output for {name}")
    english_excerpts = None
    for suffix, language in (("", "en"), (".zh-TW", "zh-TW")):
        readme = (ROOT / f"README{suffix}.md").read_text()
        sources = ["examples/quickstart.cv", "examples/onehot.cv", "tutorial/controls.cv"]
        if re.findall(r"```verilog\n(.*?)```", readme, re.S) != [(ROOT / f).read_text() for f in sources]:
            raise AssertionError(f"stale README in {language}")
        manual = (ROOT / f"docs/language.{language}.md").read_text()
        excerpts = re.findall(r"\]\(\.\./([\w./]+)#L(\d+)-L(\d+)\)\n\n~~~verilog\n(.*?)\n~~~", manual, re.S)
        if not excerpts or len(excerpts) != manual.count("~~~verilog"):
            raise AssertionError(f"unlinked code block in {language}")
        if language == "en":
            english_excerpts = excerpts
        elif excerpts != english_excerpts:
            raise AssertionError("language references show different source excerpts")
        for path, first, last, snippet in excerpts:
            lines = (ROOT / path).read_text().splitlines()[int(first)-1:int(last)]
            if dedent("\n".join(lines)) != snippet:
                raise AssertionError(f"stale {language} excerpt from {path}:{first}-{last}")
        pairs = (ROOT / f"docs/optimization.{language}.md").read_text()
        blocks = re.findall(r"\(\.\./showcase/([a-z_]+\.cv)\)\n\n```verilog\n(.*?)```", pairs, re.S)
        if sorted(f for f, _ in blocks) != sorted(f.name for f in (ROOT/"showcase").glob("*_*.cv")):
            raise AssertionError(f"incomplete design pairs in {language}")
        for name, snippet in blocks:
            source = (ROOT / "showcase" / name).read_text()
            if dedent(source.split(");\n",1)[1].split("endmodule")[0]) != snippet:
                raise AssertionError(f"stale {language} example {name}")
        guide = (ROOT / f"docs/analysis.{language}.md").read_text()
        samples = re.findall(r"```verilog\n(.*?)```", guide, re.S)
        designs = ["pip_width", "prefetch_fifo", "bit_window"]
        if len(samples) != len(designs):
            raise AssertionError(f"missing {language} tutorial excerpt")
        for name, sample in zip(designs, samples):
            if sample not in (ROOT / f"tutorial/{name}.cv").read_text():
                raise AssertionError(f"stale {language} tutorial excerpt {name}")
        for topic in ("analysis", "lsp"):
            page = (ROOT / f"docs/{topic}.{language}.md").read_text()
            if language == "en" and re.search(r"[一-鿿]", page.replace("繁體中文", "")):
                raise AssertionError(f"unexpected Chinese text in English {topic}")
            for link in re.findall(r"\]\((\.\.?/[^)#]+)", page):
                if not (ROOT / "docs" / link).is_file():
                    raise AssertionError(f"missing {language} target {link}")
        top = ROOT.parent / f"README{suffix}.md"
        if top.exists():
            if (ROOT / sources[0]).read_text() not in top.read_text():
                raise AssertionError(f"stale top-level example in {language}")
            page=top.read_text()
            pipeline=dedent("\n".join((ROOT/"examples/pipeline.cv").read_text().splitlines()[11:13]))
            if pipeline not in page:
                raise AssertionError(f"stale pip example in {language}")
            amba=json.loads((ROOT/"benchmarks/amba.json").read_text())
            logic=json.loads((ROOT/"benchmarks/logic.json").read_text())
            comparisons=[(logic["hand"],logic["pip"])]
            for name, alt in amba.items():
                if not name.endswith("_original"):
                    comparisons.append((amba[name.rsplit("_",1)[0]+"_original"],alt))
            for old,new in comparisons:
                x,y=old["area_um2"],new["area_um2"]
                if f"| {x:,.3f} | {y:,.3f} | {(y/x-1)*100:+.2f}% |" not in page:
                    raise AssertionError(f"stale comparison in {language}: {x} -> {y}")
        print(f"PASS {language} README, {len(excerpts)} language excerpts and {len(blocks)} design snippets")


if __name__ == "__main__":
    main()

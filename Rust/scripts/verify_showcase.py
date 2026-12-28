"""Optional RTL simulations. No synthesis tools or cell libraries are needed."""
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "showcase"
BIN = ROOT / "target/debug/clockverilog"


def simulate(folder, tb, files, src=SRC):
    out = folder / "sim"
    run(["iverilog", "-g2005", "-s", tb, "-o", out, src / (tb + ".v"), *files], check=True)
    run(["vvp", out], check=True)


def main():
    run(["cargo", "build", "--locked", "--offline"], cwd=ROOT, check=True)
    with TemporaryDirectory() as d:
        folder = Path(d)
        rtl = folder / "pairs.v"
        for flags in ([], ["--no-attributes"], ["-B", "-b", "4"]):
            run([BIN, *sorted(SRC.glob("*_*.cv")), *flags, "-o", rtl], check=True)
            simulate(folder, "tb_pairs", [rtl])
        tutorial = ROOT / "tutorial"
        for flags in ([], ["-B", "--no-attributes"]):
            run([BIN, tutorial/"cdc_branches.cv", *flags, "-o", rtl], check=True)
            simulate(folder, "tb_cdc_branches", [rtl], tutorial)
        model = folder / "cell.v"
        model.write_text("module USER_BUF(input A,output Z); assign Z=A; endmodule\n")
        for flags in (["-f", "64"], ["-B", "--no-attributes"],
                      ["-B", "-b", "4", "--buffer-cell", "USER_BUF"]):
            run([BIN, SRC/"top.cv", SRC/"leaf.cv", *flags, "-o", rtl], check=True)
            simulate(folder, "tb_groups", [rtl, model])


if __name__ == "__main__":
    main()

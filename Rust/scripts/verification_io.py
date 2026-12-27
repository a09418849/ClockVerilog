"""Test inputs, checksums and command logging for compiler verification."""
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


@dataclass
class Fixture:
    name: str
    source: str
    minimum: int = 3
    expected_error: str = ""
    top: str = ""


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def run_logged(argv, path, cwd=ROOT):
    argv = [str(arg) for arg in argv]
    result = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, timeout=90)
    path.with_suffix(".stdout").write_text(result.stdout)
    path.with_suffix(".stderr").write_text(result.stderr)
    write_json(path.with_suffix(".command.json"), {"argv": argv, "exit": result.returncode})
    return result

#!/usr/bin/env python3
"""Compatibility launcher for the Rust generator."""
from pathlib import Path
import subprocess
import sys

args = sys.argv[1:]
features = ["--features", "gpu"] if "--gpu" in args else []
sys.exit(subprocess.call(
    ["cargo", "run", "--release", *features, "--", *args],
    cwd=Path(__file__).resolve().parents[1],
))

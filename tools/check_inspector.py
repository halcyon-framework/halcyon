#!/usr/bin/env python3
"""Check Inspector code and panel data in four previously built hello_world files."""

import argparse
import hashlib
import mmap
import re
import shutil
import subprocess
import sys
from pathlib import Path


TEXT_SYMBOL = re.compile(rb"^[0-9a-fA-F]+\s+[tT]\s+(\S+)$")
INSPECTOR_PATH = re.compile(
    rb"^_+(?:ZN7halcyon4core9inspector|R[A-Za-z0-9_]*?7halcyon4core9inspector)(?=[0-9uN])"
)
PANEL_TEXT = (b"Halcyon Inspector", b"Ctrl+Shift+I Close", b"Ctrl+Shift+U Select hover", b"Ctrl+Shift+P Preview")


def inspect(nm, path):
    binary = path.resolve(strict=True)
    if not binary.is_file():
        raise ValueError(f"{binary} is not a regular file")
    symbols = subprocess.run(
        [nm, "-an", str(binary)], check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE
    )
    text = [
        match[1]
        for line in symbols.stdout.splitlines()
        if (match := TEXT_SYMBOL.fullmatch(line.strip()))
    ]
    if not any(symbol in (b"main", b"_main") for symbol in text) or not any(
        symbol.lstrip(b"_").startswith((b"ZN", b"R")) for symbol in text
    ):
        raise ValueError(f"{binary} has no conclusive unstripped Rust executable symbols")
    inspector_symbols = sum(bool(INSPECTOR_PATH.match(symbol)) for symbol in text)
    with binary.open("rb") as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        counts = []
        for literal in PANEL_TEXT:
            count = 0
            start = 0
            while (position := data.find(literal, start)) != -1:
                count += 1
                start = position + len(literal)
            counts.append(count)
        return binary, len(data), hashlib.sha256(data).hexdigest(), inspector_symbols, counts


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog=(
            "Uses nm text symbols and exact shipped panel strings. Positive controls are required "
            "in both profiles. Match each path to its Cargo build receipt. This byte-level check "
            "does not establish the build configuration or replace a source audit of cfg exclusions."
        ),
    )
    parser.add_argument("debug_off", type=Path)
    parser.add_argument("debug_on", type=Path)
    parser.add_argument("release_off", type=Path)
    parser.add_argument("release_on", type=Path)
    args = parser.parse_args()
    nm = shutil.which("nm")
    if nm is None:
        parser.exit(1, "Inspector artifact check requires nm.\n")

    failed = False
    for role, expected in (("debug_off", False), ("debug_on", True), ("release_off", False), ("release_on", True)):
        try:
            path, size, digest, symbols, counts = inspect(nm, getattr(args, role))
        except (OSError, ValueError, subprocess.CalledProcessError) as error:
            print(f"{role}: {error}", file=sys.stderr)
            failed = True
            continue
        valid = (symbols > 0 and all(counts)) if expected else (symbols == 0 and not any(counts))
        failed |= not valid
        print(f"{role}: {'pass' if valid else 'FAIL'} {path}  bytes={size}  sha256={digest}  code={symbols}  data={counts}")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())

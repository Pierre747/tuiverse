#!/usr/bin/env python3
"""Lists what catalog entries claim: manager, package, commands, tab-separated.

    python3 tests/catalog.py [entry.toml...] > claims.tsv

Without arguments: every entry. `tests/catalog.sh` then checks the claims.
"""
import pathlib
import sys
import tomllib

root = pathlib.Path(__file__).parent.parent / "crates/core/catalog"
for path in [pathlib.Path(a) for a in sys.argv[1:]] or sorted(root.glob("*.toml")):
    entry = tomllib.loads(path.read_text())
    for manager, names in entry.get("packages", {}).items():
        for name in names:
            print(manager, name, ",".join(entry["commands"]), path.stem, sep="\t")

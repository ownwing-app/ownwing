#!/usr/bin/env python3
"""docs/configuration.md lists every variable of .env.example, in the same order.

    python3 tools/scripts/agent/config-docs.py   # run by tools/scripts/agent/checks.sh stack
A variable is a line `NAME=` in .env.example, and a table row starting with `| `NAME` |` in the doc.
"""
import os, re, sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
env = re.findall(r"^([A-Z_][A-Z0-9_]*)=", open(os.path.join(REPO, ".env.example"), encoding="utf-8").read(), re.M)
doc = re.findall(r"^\| `([A-Z_][A-Z0-9_]*)` \|", open(os.path.join(REPO, "docs", "configuration.md"), encoding="utf-8").read(), re.M)
if env == doc:
    print(f"docs/configuration.md matches .env.example ({len(env)} variables)")
    sys.exit(0)
print("docs/configuration.md is out of step with .env.example")
for name in env:
    if name not in doc:
        print(f"  missing from the doc: {name}")
for name in doc:
    if name not in env:
        print(f"  not in .env.example: {name}")
if set(env) == set(doc):
    print("  same variables, different order")
sys.exit(1)

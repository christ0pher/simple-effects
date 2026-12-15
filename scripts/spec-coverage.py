#!/usr/bin/env python3
"""Coverage of docs/spec.md: every rule (### SFX-NNN), the `// spec:` comments naming it under
crates/ and xtask/, the files its **Tests:** line names (must exist), and unknown ids in comments.

    scripts/spec-coverage.py            summary + untested rules + problems
    scripts/spec-coverage.py SFX-012    one rule: title, tests naming it
    scripts/spec-coverage.py --json     everything as JSON

Exit status 1 when an id in a comment is unknown or a Tests: path is missing.
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPEC = os.path.join(ROOT, "docs", "spec.md")

rules, order = {}, []
cur = None
for line in open(SPEC, encoding="utf-8"):
    m = re.match(r"^### (SFX-\d{3}) (.*)", line)
    if m:
        cur = m.group(1)
        rules[cur] = {"title": m.group(2).strip(), "tests": [], "listed": [], "withdrawn": False}
        order.append(cur)
        continue
    if cur and line.startswith("- **Tests:**"):
        rules[cur]["listed"] += re.findall(r"(?:crates|xtask)/[\w./-]+", line)
    if cur and "withdrawn" in line.lower() and line.startswith("- **"):
        rules[cur]["withdrawn"] = True

unknown = []
for d, _, files in (w for top in ("crates", "xtask") for w in os.walk(os.path.join(ROOT, top))):
    for f in files:
        if not f.endswith((".rs", ".wesl")):
            continue
        p = os.path.join(d, f)
        rel = os.path.relpath(p, ROOT)
        for n, line in enumerate(open(p, encoding="utf-8", errors="replace"), 1):
            m = re.search(r"// spec: (.*)", line)
            if not m:
                continue
            for rid in re.findall(r"SFX-\d{3}", m.group(1)):
                if rid in rules:
                    rules[rid]["tests"].append(f"{rel}:{n}")
                else:
                    unknown.append(f"{rel}:{n} {rid}")

missing = [(r, p) for r in order for p in rules[r]["listed"] if not os.path.exists(os.path.join(ROOT, p))]
untested = [r for r in order if not rules[r]["tests"] and not rules[r]["withdrawn"]]

args = sys.argv[1:]
if args and args[0] == "--json":
    print(json.dumps({"rules": rules, "untested": untested, "unknown": unknown,
                      "missing_test_paths": missing}, indent=1))
elif args:
    for rid in args:
        r = rules.get(rid)
        if not r:
            print(f"{rid}: unknown"); continue
        print(f"{rid} {r['title']}\n  listed: {', '.join(r['listed']) or '-'}")
        for t in r["tests"]:
            print(f"  test: {t}")
        if not r["tests"]:
            print("  no // spec: comment names it")
else:
    print(f"{len(order)} rules, {len(order) - len(untested)} named by tests, {len(untested)} untested")
    for r in untested:
        print(f"  untested: {r} {rules[r]['title']}")
    for u in unknown:
        print(f"  unknown id: {u}")
    for r, p in missing:
        print(f"  {r}: Tests: path missing: {p}")
sys.exit(1 if unknown or missing else 0)

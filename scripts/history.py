#!/usr/bin/env python3
"""Search the library's history: docs/HISTORY.md (the commits made before the release: those of
this repository's private predecessor, shown as `old`, and those made in christ0pher/flx before
it, shown as `flx`) and this repository's own git log (`here`), as one list, newest first.

    scripts/history.py TERM…            commits whose subject or message matches every TERM
                                        (case-insensitive regex)
    scripts/history.py --unit SE2d      commits of a unit (subject or message names it)
    scripts/history.py --rule SFX-075   commits naming a spec rule
    scripts/history.py --file PATH      commits that changed a file (substring of the path)
    scripts/history.py --since 2026-10-29 [--until DATE]
    scripts/history.py --show HASH      one commit in full (message and files)
    scripts/history.py --list           every commit, one line each

Filters combine. Without --show, matches print one line each (hash, date, where, subject);
add --full for the messages. --json prints the matches as JSON.
"""
import json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HISTORY = os.path.join(ROOT, "docs", "HISTORY.md")
GIT = ["env", "-u", "DEVELOPER_DIR", "-u", "SDKROOT", "git", "-C", ROOT]


def recorded_commits():
    """The commits docs/HISTORY.md holds. A `# ` heading starts a part: the one naming
    christ0pher/flx holds that repository's commits, the other this repository's from before
    its release."""
    text = open(HISTORY, encoding="utf-8").read()
    repo = "old"
    for part in re.split(r"^(?=##? )", text, flags=re.M):
        if part.startswith("# "):
            repo = "flx" if "christ0pher/flx" in part.split("\n", 1)[0] else "old"
            continue
        if not part.startswith("## "):
            continue
        head, _, rest = part[3:].partition("\n")
        h, d, s = head.split(" ", 2)
        m = re.search(r"```text\n(.*?)\n```", rest, re.S)
        f = re.search(r"^Files: (.*)$", rest, re.M)
        files = re.findall(r"`([^`]+)`", f.group(1)) if f else []
        yield {"hash": h, "date": d, "subject": s, "body": m.group(1) if m else "",
               "files": files, "repo": repo}


def own_commits():
    try:
        out = subprocess.run(GIT + ["log", "--date=short", "--name-only",
                                    "--format=%x01%h%x02%ad%x02%s%x02%b%x03"],
                             capture_output=True, text=True, check=True).stdout
    except (subprocess.CalledProcessError, FileNotFoundError):
        return
    for e in out.split("\x01")[1:]:
        meta, _, files = e.partition("\x03")
        h, d, s, b = meta.split("\x02")
        body = "\n".join(l for l in b.strip().split("\n")
                         if not re.match(r"^(Co-Authored-By|Claude-Session):", l)).strip()
        yield {"hash": h, "date": d, "subject": s, "body": body,
               "files": files.split(), "repo": "here"}


def main(argv):
    opts, terms, i = {}, [], 0
    flags = {"--unit", "--rule", "--file", "--since", "--until", "--show"}
    while i < len(argv):
        a = argv[i]
        if a in flags:
            opts[a] = argv[i + 1]; i += 2
        elif a in ("--full", "--json", "--list", "-h", "--help"):
            opts[a] = True; i += 1
        else:
            terms.append(a); i += 1
    if "-h" in opts or "--help" in opts or not (opts or terms):
        print(__doc__); return 0

    commits = list(own_commits()) + list(recorded_commits())  # each part newest first
    if "--show" in opts:
        hit = [c for c in commits if c["hash"].startswith(opts["--show"])]
        for c in hit:
            print(f"{c['hash']} {c['date']} ({c['repo']}) {c['subject']}\n")
            if c["body"]:
                print(c["body"] + "\n")
            print("Files:\n  " + "\n  ".join(c["files"]))
        return 0 if hit else 1

    def text(c):
        return c["subject"] + "\n" + c["body"]

    out = []
    for c in commits:
        if any(not re.search(t, text(c), re.I) for t in terms):
            continue
        if "--unit" in opts and not re.search(rf"\b{re.escape(opts['--unit'])}\b", text(c), re.I):
            continue
        if "--rule" in opts and opts["--rule"].upper() not in text(c).upper() \
                and not rule_in_range(opts["--rule"].upper(), text(c)):
            continue
        if "--file" in opts and not any(opts["--file"] in f for f in c["files"]):
            continue
        if "--since" in opts and c["date"] < opts["--since"]:
            continue
        if "--until" in opts and c["date"] > opts["--until"]:
            continue
        out.append(c)

    if "--json" in opts:
        print(json.dumps(out, indent=1))
    else:
        for c in out:
            print(f"{c['hash']} {c['date']} {c['repo']:4} {c['subject']}")
            if "--full" in opts and c["body"]:
                print("    " + c["body"].replace("\n", "\n    ") + "\n")
        print(f"-- {len(out)} of {len(commits)} commits", file=sys.stderr)
    return 0 if out else 1


def rule_in_range(rule, text):
    """SFX-012 is named by "SFX-010..SFX-015" too."""
    n = int(rule.split("-")[1])
    for a, b in re.findall(r"SFX-(\d{3})\s*\.\.\s*SFX-(\d{3})", text):
        if int(a) <= n <= int(b):
            return True
    return False


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

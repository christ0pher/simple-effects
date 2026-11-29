---
name: history-search
description: Search the library's history — why something is the way it is, which commit or unit added a feature, what changed a file, which commits touched a spec rule — across the commits made before the release (docs/HISTORY.md: this repository's private predecessor and christ0pher/flx before it) and this repository's git log. Use before changing behaviour you did not write, when a rule or a test looks odd, when the user asks "when/why did we…", or to find the unit (SE0..SE2f) a feature came from.
---

# Searching the history

Two sources, one list, newest first:

- `docs/HISTORY.md`, the commits from before the release, in two parts:
  - `old`: the 103 commits of this repository's private predecessor (SE2f to REL6,
    2026-10-30..2026-11-29). The public repository starts from one commit made of their result.
    `docs/STATUS.md` names units by these hashes.
  - `flx`: the 104 commits of the branch `simple-effects` in christ0pher/flx (SE0 to SE2e,
    2026-10-28..29), with paths as in this repository; files that stayed in the port are
    marked `(flx)`.
  Each commit has its full message and the files it changed. Neither part's hashes exist
  here: never `git show` them in this repository, use `scripts/history.py --show HASH`.
- This repository's `git log` (`here`: from the release's first commit on).

`scripts/history.py` reads both.

## Steps

```sh
scripts/history.py --unit SE2d                 # the commits of a unit
scripts/history.py --rule SFX-075              # commits naming a rule (ranges like SFX-070..SFX-080 count)
scripts/history.py --file control/cli.rs       # commits that changed a file (substring of the path)
scripts/history.py reflection probe            # every term must match subject or message (regex, any case)
scripts/history.py --since 2026-10-29 --full   # with the messages
scripts/history.py --show 22a605c              # one commit: message and files
scripts/history.py --list                      # one line per commit
scripts/history.py --unit SE2 --json           # as JSON
```

Filters combine (`--unit SE1b --file looks/`). The exit status is 1 when nothing matched.

Then read what the commit points at: the unit's row in `docs/STATUS.md`, its rules in
`docs/spec.md` (`just spec SFX-NNN` lists the tests naming a rule), the code as it is now. For
a commit of this repository (`here`), `git show HASH` has the diff; the diff of a recorded
commit (`old`, `flx`) is not here (the code it changed is, in its later state).

Review and verify fixes are commits too: search for `verify`, `review` or `fix` with a unit
(`scripts/history.py --unit SE2 verify`) to see the defects found and why the code is shaped
to avoid them.

## Report

The commits found (hash, date, subject), what they say about the question, and the files or
rules to read next.

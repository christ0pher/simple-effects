---
name: spec-coverage
description: Check docs/spec.md's rule coverage — which SFX rules are named by tests (`// spec:` comments), unknown ids, Tests: paths that do not exist. Use before calling a unit done, after writing or editing spec rules, or when asked what is left to test.
---

# Spec coverage

The spec is `docs/spec.md`: numbered rules `### SFX-NNN Title` with **Source** (where the idea
came from; `src/…` citations point into the public-domain Freelancer decompilation the library
started next to, for information only), **Oracle**, **Rule** and **Tests** lines. A test names
the rules it proves with a comment right above it: `// spec: SFX-012` (several: `SFX-075,
SFX-077`).

## Steps

```sh
just spec                 # summary, untested rules, unknown ids, missing Tests: paths
just spec SFX-012 SFX-013 # one or more rules: title, listed test files, the tests naming it
scripts/spec-coverage.py --json
```

## Pass

- Every rule the unit added or amended is named by at least one test, and that test checks the
  rule's oracle (read it; a comment on an unrelated test does not count).
- No unknown ids, no missing **Tests:** paths (`just spec` exits 1 on either; `just check` runs it).

On failure: write the missing test, or fix the id; never delete a rule to make it pass (a rule
that no longer applies says so: `withdrawn` in its lines, with why).

## Report

The counts, the rules of the unit with the tests naming them, and anything untested.

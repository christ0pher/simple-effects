#!/usr/bin/env bash
# The repository's settings on GitHub (spec docs/spec.md SFX-254), applied at a release
# (docs/RELEASING.md) and whenever a payload changed:
#
#   scripts/github-settings.sh OWNER/REPO            prints what it would send; changes nothing
#   scripts/github-settings.sh OWNER/REPO --apply    sends it
#
# It needs `gh`, signed in as an admin of the repository. Every payload is a file under
# .github/settings/ or .github/rulesets/ and is sent as it stands (one of them after the
# maintainer's numeric id took its placeholder's place). Running it again changes nothing
# further: settings are set, not added, and a ruleset is found by its name and updated.
# Without --apply it is also the way to read the settings back: it shows what is there now,
# and for each ruleset whether it is as its file.
#
# What it sets, and what GitHub's free plan gives only to a public repository (so the script
# refuses to apply to a private one instead of applying half):
#
#   repository.json            default branch, merge methods, head branches deleted
#   security.json              secret scanning and push protection            public
#   (no payload)               Dependabot alerts and security updates
#   (no payload)               private vulnerability reporting                public
#   actions-permissions.json   only selected actions, pinned to a commit
#   actions-selected.json      GitHub's own actions and the ones named        public (the names)
#   actions-workflow.json      read-only token, no approving of pull requests
#   actions-fork-approval.json approval before a fork's workflows run         public
#   pages.json                 Pages built by the workflow                    public
#   environment-*.json         who may deploy where                           public
#   rulesets/*.json            main, develop, tags `v*`                       public
set -euo pipefail

usage() {
    echo "usage: scripts/github-settings.sh OWNER/REPO [--apply]" >&2
    echo "       without --apply it prints what it would send and changes nothing" >&2
    exit 2
}

repo=""
apply=0
for arg in "$@"; do
    case "$arg" in
        --apply) apply=1 ;;
        -*) usage ;;
        *)
            [ -z "$repo" ] || usage
            repo="$arg"
            ;;
    esac
done
case "$repo" in
    "" | */*/* | /* | */ | *[!A-Za-z0-9._/-]*) usage ;;
    */*) ;;
    *) usage ;;
esac
owner="${repo%%/*}"
api="repos/$repo"
cd "$(dirname "$0")/.."

if ! command -v gh > /dev/null 2>&1; then
    echo "not run: gh, GitHub's command line, is not installed (or not on the path)" >&2
    exit 1
fi
if ! gh auth status > /dev/null 2>&1; then
    echo "not run: gh is not signed in, or its token is no longer valid (gh auth login)" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
headers=(-H "Accept: application/vnd.github+json" -H "X-GitHub-Api-Version: 2022-11-28")

# A read. The method is always spelled out: gh sends a POST as soon as a request has a field.
# Its status says what happened: 0, GitHub answered (the answer is printed); 4, there is
# nothing at that address (a 404); anything else, the read failed, and "$work/refusal" holds
# what gh said.
now() {
    local answer refusal
    if answer=$(gh api --method GET "${headers[@]}" "$@" 2> "$work/error"); then
        printf '%s\n' "$answer"
        return 0
    fi
    refusal=$(sed -n 's/^gh: //p' "$work/error")
    printf '%s' "${refusal:-no answer}" > "$work/refusal"
    case "$refusal" in
        *"(HTTP 404)"*) return 4 ;;
    esac
    return 1
}

# A read the script decides by, always as `name=$(need …)` on a line of its own, so its
# failure ends the script. Nothing there (a 404) is an answer: nothing is printed. A read
# that fails stops an application; a dry run says so and goes on as if nothing were there.
need() {
    local status=0
    now "$@" || status=$?
    case "$status" in
        0 | 4) return 0 ;;
    esac
    if [ "$apply" = 1 ]; then
        echo "stopped, the rest is not applied: $1 could not be read: $(cat "$work/refusal")" >&2
        return 1
    fi
    echo "  ($1 could not be read: $(cat "$work/refusal"); taken as not there in this dry run)" >&2
}

# The one place that changes anything on GitHub, and only with --apply.
#   change METHOD PATH [FILE [WHAT-THE-FILE-IS]]
change() {
    local method="$1" path="$2" file="${3-}" shown="${4-${3-}}"
    if [ "$apply" != 1 ]; then
        echo "would send: $method $path${shown:+ < $shown}"
        return 0
    fi
    echo "sending:    $method $path${shown:+ < $shown}"
    if [ -n "$file" ]; then
        gh api --method "$method" "${headers[@]}" "$path" --input "$file" > /dev/null
    else
        gh api --method "$method" "${headers[@]}" "$path" > /dev/null
    fi
}

# What is there now, for the reader to compare with the payload. Never decides anything.
state() {
    local label="$1" found status=0
    shift
    found=$(now "$@") || status=$?
    case "$status" in
        0) echo "  now, $label: ${found:-(nothing)}" ;;
        4) echo "  now, $label: not there" ;;
        *) echo "  now, $label: not readable ($(cat "$work/refusal"))" ;;
    esac
}

# The same for a setting that is only on or off: its address answers, or is not there.
switch() {
    local label="$1" status=0
    shift
    now "$@" > /dev/null || status=$?
    case "$status" in
        0) echo "  now, $label: on" ;;
        4) echo "  now, $label: off" ;;
        *) echo "  now, $label: not readable ($(cat "$work/refusal"))" ;;
    esac
}

section() {
    echo
    echo "== $1"
}

# ---- Before anything is sent ----

if ! visibility=$(now "$api" --jq .visibility); then
    echo "not run: $repo could not be read: $(cat "$work/refusal")" >&2
    exit 1
fi
echo "$repo is ${visibility:-of unknown visibility}"
if [ "$apply" = 1 ]; then
    if [ "$visibility" != public ]; then
        echo "not applied: rulesets, secret scanning, private vulnerability reporting, the approval of" >&2
        echo "forks' workflows, Pages and environments need a public repository on the free plan." >&2
        exit 1
    fi
    for branch in develop main; do
        found=$(need "$api/branches/$branch" --jq .name)
        if [ "$found" != "$branch" ]; then
            echo "not applied: the repository has no branch $branch" >&2
            exit 1
        fi
    done
else
    echo "a dry run: nothing is changed (--apply sends what is printed)"
    if [ "$visibility" != public ]; then
        echo "--apply would refuse this repository: it is not public, and on the free plan most of"
        echo "these settings exist for a public repository only."
    fi
fi

# ---- The repository ----

section "the default branch and the merge settings"
state "the repository" "$api" --jq '{default_branch, allow_merge_commit, allow_squash_merge, allow_rebase_merge, allow_auto_merge, delete_branch_on_merge}'
change PATCH "$api" .github/settings/repository.json

# ---- Security ----

section "secret scanning with push protection, Dependabot, private vulnerability reports"
state "security_and_analysis" "$api" --jq .security_and_analysis
change PATCH "$api" .github/settings/security.json
switch "Dependabot alerts" "$api/vulnerability-alerts"
change PUT "$api/vulnerability-alerts"
state "Dependabot security updates" "$api/automated-security-fixes"
change PUT "$api/automated-security-fixes"
state "private vulnerability reporting" "$api/private-vulnerability-reporting"
change PUT "$api/private-vulnerability-reporting"

# ---- Actions ----

section "Actions: which actions may run, the token, forks"
state "permissions" "$api/actions/permissions"
change PUT "$api/actions/permissions" .github/settings/actions-permissions.json
state "selected actions" "$api/actions/permissions/selected-actions"
change PUT "$api/actions/permissions/selected-actions" .github/settings/actions-selected.json
state "the workflows' token" "$api/actions/permissions/workflow"
change PUT "$api/actions/permissions/workflow" .github/settings/actions-workflow.json
state "approval of forks' workflows" "$api/actions/permissions/fork-pr-contributor-approval"
change PUT "$api/actions/permissions/fork-pr-contributor-approval" .github/settings/actions-fork-approval.json

# ---- Pages and the environments ----

section "Pages, built by the workflow"
pages=$(need "$api/pages" --jq .build_type)
echo "  now, the build type: ${pages:-(no site)}"
if [ -n "$pages" ]; then
    change PUT "$api/pages" .github/settings/pages.json
else
    change POST "$api/pages" .github/settings/pages.json
fi

# An environment and the one branch or tag pattern that may deploy to it: the pattern is
# added when it is missing, every other pattern is removed.
#   environment NAME PAYLOAD POLICY-PAYLOAD TYPE PATTERN [WHAT-THE-PAYLOAD-IS]
environment() {
    local name="$1" payload="$2" policy="$3" type="$4" pattern="$5" shown="${6-$2}"
    local policies="$api/environments/$name/deployment-branch-policies" found=0 listed there="" id kind value
    state "the environment $name" "$api/environments/$name" --jq '{protection_rules: [.protection_rules[]? | {type, reviewers: [.reviewers[]? | .reviewer.login]}], deployment_branch_policy}'
    change PUT "$api/environments/$name" "$payload" "$shown"
    listed=$(need "$policies" --jq '.branch_policies[] | "\(.id) \(.type // "branch") \(.name)"')
    while read -r id kind value; do
        [ -n "$id" ] || continue
        there="$there${there:+; }$kind $value"
    done <<< "$listed"
    echo "  now, the patterns that may deploy: ${there:-(none)}"
    while read -r id kind value; do
        [ -n "$id" ] || continue
        if [ "$kind" = "$type" ] && [ "$value" = "$pattern" ]; then
            found=1
        else
            change DELETE "$policies/$id"
        fi
    done <<< "$listed"
    if [ "$found" = 1 ]; then
        echo "  the $type pattern $pattern is there"
    else
        change POST "$policies" "$policy"
    fi
}

section "the environment github-pages: only main deploys the site"
environment github-pages .github/settings/environment-github-pages.json \
    .github/settings/environment-github-pages-policy.json branch main

section "the environment release: only tags v*, after the maintainer's approval"
maintainer=$(need "users/$owner" --jq .id)
case "$maintainer" in
    "" | *[!0-9]*)
        if [ "$apply" = 1 ]; then
            echo "stopped, the rest is not applied: no numeric id for the user $owner" >&2
            exit 1
        fi
        maintainer=0
        echo "  (the id of $owner could not be read; 0 stands in for it in this dry run)"
        ;;
esac
sed "s/\"MAINTAINER_ID\"/$maintainer/" .github/settings/environment-release.json > "$work/environment-release.json"
environment release "$work/environment-release.json" \
    .github/settings/environment-release-policy.json tag 'v*' \
    ".github/settings/environment-release.json (MAINTAINER_ID: the id of $owner, $maintainer)"

section "the environment release-tag: only main tags a release"
environment release-tag .github/settings/environment-release-tag.json \
    .github/settings/environment-release-tag-policy.json branch main

# ---- The rulesets ----

# A ruleset on GitHub against its file: the enforcement, who bypasses it, the refs and the
# rules (each rule of the file with its parameters among the ruleset's, as many rules as the
# file has, the same required checks in the same order). gh's --jq does the comparing; the
# file is put into the filter as it stands (JSON is a value of that language).
compared() {
    local id="$1" file="$2"
    now "$api/rulesets/$id" --jq "($(cat "$file")) as \$want
        | [ (if .enforcement != \$want.enforcement then \"enforcement\" else empty end),
            (if ((.bypass_actors // []) | length) != (\$want.bypass_actors | length)
                or (((.bypass_actors // []) | contains(\$want.bypass_actors)) | not)
             then \"bypass_actors\" else empty end),
            (if .conditions.ref_name.include != \$want.conditions.ref_name.include
                or .conditions.ref_name.exclude != \$want.conditions.ref_name.exclude
             then \"conditions\" else empty end),
            (if (.rules | length) != (\$want.rules | length)
                or ((.rules | contains(\$want.rules)) | not)
                or ([.rules[] | select(.type == \"required_status_checks\") | .parameters.required_status_checks[].context]
                    != [\$want.rules[] | select(.type == \"required_status_checks\") | .parameters.required_status_checks[].context])
             then \"rules\" else empty end) ]
        | if length == 0 then \"as its file\" else \"DIFFERS from its file in: \" + join(\", \") end"
}

section "the rulesets: main, develop, tags v*"
existing=$(need "$api/rulesets?per_page=100" --jq '.[] | "\(.id) \(.enforcement) \(.name)"')
while read -r id enforcement name; do
    [ -n "$id" ] || continue
    if [ ! -f ".github/rulesets/$name.json" ]; then
        if [ "$enforcement" = active ]; then
            echo "  now, an ACTIVE ruleset that has no file here: $name ($id). It is left as it is."
        else
            echo "  now, a ruleset that has no file here ($enforcement): $name ($id)"
        fi
    fi
done <<< "$existing"
for file in .github/rulesets/*.json; do
    name=$(basename "$file" .json)
    id=$(printf '%s\n' "$existing" | sed -n "s/^\([0-9][0-9]*\) [a-z]* $name\$/\1/p")
    id="${id%%[!0-9]*}"
    if [ -n "$id" ]; then
        status=0
        found=$(compared "$id" "$file") || status=$?
        if [ "$status" = 0 ]; then
            echo "  now, the ruleset $name ($id): ${found:-not compared}"
        else
            echo "  now, the ruleset $name ($id): not readable ($(cat "$work/refusal"))"
        fi
        change PUT "$api/rulesets/$id" "$file"
    else
        echo "  now, the ruleset $name: not there"
        change POST "$api/rulesets" "$file"
    fi
done

echo
if [ "$apply" = 1 ]; then
    echo "applied. Run it again without --apply to read the settings back."
else
    echo "nothing was changed."
fi

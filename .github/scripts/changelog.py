#!/usr/bin/env python3
"""Put the Changelog at the top of a Release's notes.

The Changelog lists the pull requests merged since the previous version tag,
grouped by label (docs/releasing.md#changelog). Pull requests with none of the
listed labels are left out.

Usage, from a clone with every tag fetched and `gh` signed in:

    changelog.py v0.2.0             # rewrite the notes of Release v0.2.0
    changelog.py v0.2.0 --dry-run   # print the Changelog only

Running it again replaces the Changelog it wrote before, so it is safe to rerun.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys

# (label, heading), in the order the sections appear. A pull request with
# several of these labels is listed only under the first.
SECTIONS = [
    ("feature", "Features"),
    ("enhancement", "Enhancements"),
    ("bug", "Bug fixes"),
    ("dependencies", "Dependencies"),
]
EMPTY = "Just some minor enhancements"
HEADING = "## What's changed"
# Marks the Changelog in the notes, so a rerun replaces it.
START, END = "<!-- changelog -->", "<!-- /changelog -->"
VERSION_TAG = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def run(*args: str) -> str:
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def previous_tag(tag: str, tags: list[str]) -> str | None:
    """The highest version tag below `tag`, or None for the first Release."""
    version = lambda t: tuple(map(int, VERSION_TAG.match(t).groups()))
    older = [t for t in tags if VERSION_TAG.match(t) and version(t) < version(tag)]
    return max(older, key=version, default=None)


def author(user: dict) -> str:
    """`[@login](profile)`; a bot links to its app page."""
    login = user["login"]
    if user.get("type") == "Bot":
        name = login.removesuffix("[bot]")
        return f"[@{name}](https://github.com/apps/{name})"
    return f"[@{login}]({user['html_url']})"


def render(prs: list[dict]) -> str:
    """The Changelog for pull requests in merge order."""
    lines = [HEADING, ""]
    listed = set()
    for label, heading in SECTIONS:
        section = [
            pr
            for pr in prs
            if pr["number"] not in listed and label in {l["name"] for l in pr["labels"]}
        ]
        if not section:
            continue
        lines += [f"### {heading}", ""]
        for pr in section:
            listed.add(pr["number"])
            lines.append(
                f"- [#{pr['number']}]({pr['html_url']}): {pr['title']} by {author(pr['user'])}"
            )
        lines.append("")
    if not listed:
        lines += [EMPTY, ""]
    return "\n".join(lines).rstrip() + "\n"


def merged_prs(repo: str, since: str | None, tag: str) -> list[dict]:
    """Pull requests whose merge commit lies in since..tag, oldest first."""
    commits = run("git", "rev-list", "--first-parent", "--reverse", f"{since}..{tag}" if since else tag)
    prs, seen = [], set()
    for sha in commits.split():
        for pr in json.loads(run("gh", "api", f"repos/{repo}/commits/{sha}/pulls")):
            if pr.get("merge_commit_sha") == sha and pr["number"] not in seen:
                seen.add(pr["number"])
                prs.append(pr)
    return prs


def with_changelog(notes: str, changelog: str) -> str:
    """The notes with the Changelog at the top, replacing an earlier one."""
    block = f"{START}\n{changelog}{END}\n\n"
    if START in notes and END in notes:
        before, rest = notes.split(START, 1)
        after = rest.split(END, 1)[1].lstrip("\n")
        return before + block + after
    return block + notes


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("tag", help="the Release's version tag, e.g. v0.2.0")
    parser.add_argument("--dry-run", action="store_true", help="print the Changelog; change nothing")
    args = parser.parse_args()
    if not VERSION_TAG.match(args.tag):
        sys.exit(f"not a version tag: {args.tag}")

    repo = run("gh", "repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner").strip()
    since = previous_tag(args.tag, run("git", "tag", "--list").split())
    changelog = render(merged_prs(repo, since, args.tag))
    if args.dry_run:
        print(f"Since {since or 'the first commit'}:\n")
        print(changelog, end="")
        return

    notes = run("gh", "release", "view", args.tag, "--json", "body", "-q", ".body")
    subprocess.run(
        ["gh", "release", "edit", args.tag, "--notes-file", "-"],
        input=with_changelog(notes, changelog),
        text=True,
        check=True,
    )
    print(f"Changelog written to Release {args.tag} (since {since or 'the first commit'}).")


if __name__ == "__main__":
    main()

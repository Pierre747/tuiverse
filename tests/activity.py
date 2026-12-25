#!/usr/bin/env python3
"""Finds the projects of the catalog that are no longer alive, on the network.

    python3 tests/activity.py [entry.toml...]

Prints `state<TAB>entry<TAB>why`, nothing for a project that is well:

    retire  archived by its author, or silent for 24 months while neither Arch
            nor a Debian package maintains it any more
    gone    the repository does not answer: check again a week later
    package a package of the entry no longer exists on Arch or in the AUR
    moved   the repository has another address
    release no version was ever tagged
    kept    would be `retire` or `gone`, but the owner keeps it: only tell them
    hand    not on GitHub or GitLab: to be read by a person

The age alone proves nothing: a finished program still works, and distributions
keep repairing it. Nothing is changed, installed or executed.
"""
import concurrent.futures
import datetime
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).parent.parent / "crates/core/catalog"
ARCH = "https://geo.mirror.pkgbuild.com/{0}/os/x86_64/{0}.db"
SILENT = datetime.timedelta(days=730)
# Never retired, by decision of the owner of TUIverse.
ALWAYS = {"christ-cli"}


def get(url, tries=3):
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            return answer.read()
    except urllib.error.HTTPError as e:
        if e.code != 429 or tries == 1:
            raise
        time.sleep(15)
        return get(url, tries - 1)


def arch():
    names = set()
    for repo in ["core", "extra"]:
        with tarfile.open(fileobj=io.BytesIO(get(ARCH.format(repo)))) as db:
            names |= {n.rsplit("-", 2)[0] for n in db.getnames() if "/" not in n}
    return names


def aur(names):
    query = urllib.parse.urlencode([("arg[]", n) for n in sorted(names)])
    found = json.loads(get(f"https://aur.archlinux.org/rpc/v5/info?{query}"))
    return {r["Name"] for r in found["results"]}


def github(projects):
    """Several projects per request: the search accepts few of them."""
    found = {}
    for i in range(0, len(projects), 20):
        words = " ".join(f"repo:{p}" for p in projects[i : i + 20]) + " fork:true"
        query = urllib.parse.urlencode({"q": words, "per_page": 100})
        page = json.loads(get(f"https://api.github.com/search/repositories?{query}"))
        if page["incomplete_results"]:
            sys.exit("GitHub gave an incomplete answer: try again later")
        for r in page["items"]:
            found[r["full_name"].lower()] = (r["pushed_at"], r["archived"])
        time.sleep(3)
    return found


def gitlab(project):
    p = json.loads(get(f"https://gitlab.com/api/v4/projects/{urllib.parse.quote(project, safe='')}"))
    return p["last_activity_at"], p.get("archived", False)


def tags(url):
    """Number of tags, or None if the repository does not answer."""
    env = {**os.environ, "GIT_TERMINAL_PROMPT": "0"}
    try:
        command = ["git", "ls-remote", "--tags", "--", url]
        out = subprocess.run(command, capture_output=True, env=env, timeout=40)
    except subprocess.TimeoutExpired:
        return None
    return None if out.returncode else len(out.stdout.splitlines())


def main():
    files = [pathlib.Path(a) for a in sys.argv[1:]] or sorted(ROOT.glob("*.toml"))
    entries = [tomllib.loads(f.read_text()) for f in files]
    entries = [e for e in entries if not e.get("retired")]
    urls = {e["id"]: e.get("repository", e["homepage"]).rstrip("/") for e in entries}
    places = {i: re.fullmatch(r"https://(github|gitlab)\.com/([^/]+/[^/]+?)(\.git)?", u) for i, u in urls.items()}
    on = lambda site: [m[2].lower() for m in places.values() if m and m[1] == site]
    official = arch()
    wanted = {n for e in entries for n in e.get("packages", {}).get("pacman", [])}
    known = aur(wanted - official) if wanted - official else set()
    alive = github(sorted(set(on("github"))))
    alive |= {p: gitlab(p) for p in set(on("gitlab"))}
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        counts = dict(zip(urls, pool.map(lambda i: tags(urls[i]) if places[i] else 0, urls)))
    now = datetime.datetime.now(datetime.timezone.utc)
    for e in entries:
        name, packages = e["id"], e.get("packages", {})

        def say(state, why):
            if name in ALWAYS and state in ("retire", "gone"):
                state = "kept"
            print(state, name, why, sep="\t")

        for p in packages.get("pacman", []):
            if p not in official | known:
                say("package", p)
        if not places[name]:
            say("hand", urls[name])
            continue
        if counts[name] is None:
            say("gone", urls[name])
            continue
        if counts[name] == 0:
            say("release", urls[name])
        project = alive.get(places[name][2].lower())
        if project is None:
            say("moved", urls[name])
            continue
        last, archived = project
        kept = "apt" in packages or any(p in official for p in packages.get("pacman", []))
        if archived:
            say("retire", f"archived, last change {last[:10]}")
        elif now - datetime.datetime.fromisoformat(last) > SILENT and not kept:
            say("retire", f"last change {last[:10]}")


main()

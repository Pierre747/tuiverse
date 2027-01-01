#!/usr/bin/env python3
"""Proposes and checks package names of catalog entries, on the network.

    python3 tests/names.py [--check] [entry.toml...]

A name is only kept when the package declares the project of the entry as its
own, and ships at least one of its commands: `Contents` and `Homepage` (or the
same name as on Arch) of Ubuntu, `Cargo.toml` of crates.io, wheels of PyPI, `bin` of npm, the main
package of a Go module. Formulae of Homebrew do not list their commands: only
their project is checked. With `--check`, reports names already in the entries
that do not pass; otherwise, prints the names that pass, tab-separated.
"""
import concurrent.futures
import gzip
import io
import json
import pathlib
import re
import sys
import tarfile
import tomllib
import urllib.error
import urllib.parse
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).parent.parent / "crates/core/catalog"
UBUNTU = "https://archive.ubuntu.com/ubuntu/dists/resolute"
MANAGERS = ["apt", "brew", "cargo", "go", "npm", "pipx", "uv"]


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=60) as answer:
            return answer.read()
    except urllib.error.HTTPError as e:
        if e.code in (403, 404, 410):
            return None
        raise


def project(url):
    """Comparable form of an address: `github.com/owner/name`."""
    url = re.sub(r"^(git\+)?(https?|git|ssh)://(git@)?(www\.)?", "", (url or "").strip().lower())
    url = re.sub(r"[#?].*$", "", url).rstrip("/")
    url = re.sub(r"\.git$", "", url)
    if re.match(r"(github|gitlab)\.com/", url):
        url = "/".join(url.split("/")[:3])
    return url


class Ubuntu:
    def __init__(self):
        self.homepages, self.owners = {}, {}
        for part in ("main", "universe"):
            text = gzip.decompress(get(f"{UBUNTU}/{part}/binary-amd64/Packages.gz")).decode()
            for p in text.split("\n\n"):
                name = re.search(r"^Package: (.*)", p, re.M)
                home = re.search(r"^Homepage: (.*)", p, re.M)
                if name:
                    self.homepages[name[1]] = project(home[1]) if home else ""
        for line in gzip.decompress(get(f"{UBUNTU}/Contents-amd64.gz")).decode().splitlines():
            if m := re.match(r"(?:usr/)?(?:s?bin|games)/(\S+)\s+(\S+)$", line):
                for package in m[2].split(","):
                    self.owners.setdefault(m[1], set()).add(package.split("/")[-1])

    def find(self, entry, known):
        names = {n for c in entry["commands"] for n in self.owners.get(c, ())}
        for n in sorted(names):
            # Homepages differ in form or age: the name Arch uses is enough then,
            # as the package ships the command.
            same = n in [entry["id"], *known.get("pacman", [])]
            if same or (self.homepages.get(n) and self.homepages[n] in entry["projects"]):
                yield n


def cargo(entry, name):
    if len(name) < 4:
        path = f"{len(name)}/{name}" if len(name) < 3 else f"3/{name[0]}/{name}"
    else:
        path = f"{name[:2]}/{name[2:4]}/{name}"
    index = get(f"https://index.crates.io/{path.lower()}")
    versions = [json.loads(l) for l in index.splitlines()] if index else []
    versions = [v["vers"] for v in versions if not v["yanked"] and "-" not in v["vers"]]
    if not versions:
        return False
    last = max(versions, key=lambda v: [int(x) for x in v.split("+")[0].split(".")])
    crate = get(f"https://static.crates.io/crates/{name}/{name}-{last}.crate")
    files = tarfile.open(fileobj=io.BytesIO(crate))
    paths = files.getnames()
    top = f"{name}-{last}"
    manifest = tomllib.loads(files.extractfile(f"{top}/Cargo.toml").read().decode())
    package = manifest["package"]
    if not entry["projects"] & {project(package.get("repository")), project(package.get("homepage"))}:
        return False
    bins = {b["name"] for b in manifest.get("bin", [])}
    bins |= {name} if f"{top}/src/main.rs" in paths and not bins else set()
    return bool(bins & set(entry["commands"]))


def pypi(entry, name):
    """Also that the optional parts exist: `name[one,two]`."""
    name, _, extras = name.partition("[")
    extras = {e for e in extras.rstrip("]").split(",") if e}
    answer = get(f"https://pypi.org/pypi/{name}/json")
    if not answer:
        return False
    answer = json.loads(answer)
    info = answer["info"]
    if extras - set(info.get("provides_extra") or []):
        return False
    urls = {project(u) for u in [info["home_page"], *(info["project_urls"] or {}).values()]}
    if not entry["projects"] & urls:
        return False
    for f in answer["urls"]:
        if f["packagetype"] == "bdist_wheel":
            wheel = zipfile.ZipFile(io.BytesIO(get(f["url"])))
            for n in wheel.namelist():
                if n.endswith(".dist-info/entry_points.txt"):
                    text = wheel.read(n).decode().split("[console_scripts]")[-1].split("[")[0]
                    names = {l.split("=")[0].strip() for l in text.splitlines() if "=" in l}
                    return bool(names & set(entry["commands"]))
            return False
    return False


def npm(entry, name):
    answer = get(f"https://registry.npmjs.org/{urllib.parse.quote(name, safe='@')}/latest")
    if not answer:
        return False
    p = json.loads(answer)
    repository = p.get("repository")
    repository = repository.get("url") if isinstance(repository, dict) else repository
    commands = p.get("bin") or {}
    commands = {name.split("/")[-1]} if isinstance(commands, str) else set(commands)
    urls = {project(repository), project(p.get("homepage"))}
    return bool(entry["projects"] & urls and commands & set(entry["commands"]))


def go(entry, name):
    """`go install` refuses modules with `replace`, or renamed."""
    module = name
    escaped = re.sub("[A-Z]", lambda m: "!" + m[0].lower(), module)
    latest = get(f"https://proxy.golang.org/{escaped}/@latest")
    if not latest:
        return False
    version = json.loads(latest)["Version"]
    escaped_version = re.sub("[A-Z]", lambda m: "!" + m[0].lower(), version)
    files = get(f"https://proxy.golang.org/{escaped}/@v/{escaped_version}.zip")
    if not files:
        return False
    files = zipfile.ZipFile(io.BytesIO(files))
    top = f"{module}@{version}/"
    names = files.namelist()
    mod = files.read(top + "go.mod").decode() if top + "go.mod" in names else ""
    if re.search(r"^\s*(replace|exclude)\b", mod, re.M):
        return False
    if (m := re.search(r"^module\s+(\S+)", mod, re.M)) and m[1].strip('"') != module:
        return False
    last = [p for p in module.split("/") if not re.fullmatch(r"v\d+", p)][-1]
    sources = [n for n in names if re.fullmatch(re.escape(top) + r"[^/]+\.go", n) and not n.endswith("_test.go")]
    main = any(re.search(rb"^package main\b", files.read(n), re.M) for n in sources)
    return main and last in entry["commands"]


def brew(entry, name):
    first = "lib" if name.startswith("lib") else name[0]
    text = get(f"https://raw.githubusercontent.com/Homebrew/homebrew-core/HEAD/Formula/{first}/{name}.rb")
    if not text:
        return False
    text = text.decode()
    if re.search(r"^  (deprecate|disable)!", text, re.M):
        return False
    urls = re.findall(r'^\s*(?:homepage|url|head) "([^"]+)"', text, re.M)
    return bool(entry["projects"] & {project(u) for u in urls})


def load(paths):
    for path in paths:
        e = tomllib.loads(path.read_text())
        e["path"] = path
        e["projects"] = {p for p in (project(e.get("homepage")), project(e.get("repository"))) if p}
        yield e


def main():
    args = sys.argv[1:]
    check = "--check" in args
    paths = [pathlib.Path(a) for a in args if a != "--check"] or sorted(ROOT.glob("*.toml"))
    entries = list(load(paths))
    ubuntu = Ubuntu()
    language = {"cargo": "Rust", "go": "Go", "pipx": "Python"}
    test = {"cargo": cargo, "go": go, "pipx": pypi, "npm": npm, "brew": brew}

    def names(entry):
        known = entry.get("packages", {})
        likely = [entry["id"], *entry["commands"], *known.get("pacman", [])]
        likely = list(dict.fromkeys(n.lower() for n in likely))
        found = {"apt": list(ubuntu.find(entry, known))}
        for manager, function in test.items():
            wanted = known.get(manager, []) if check else likely
            if not check and entry.get("language") != language.get(manager, entry.get("language")):
                continue
            if manager == "go" and not check:
                home = entry["homepage"].removeprefix("https://").rstrip("/")
                wanted = [f"{home}/v{n}" for n in range(9, 1, -1)] + [home]
            ok = []
            for n in wanted:
                if function(entry, n):
                    ok.append(n)
                    if not check:
                        break
            found[manager] = ok
        if "pipx" in found:
            found["uv"] = found["pipx"]
        return found

    bad = 0
    with concurrent.futures.ThreadPoolExecutor(32) as pool:
        for entry, found in zip(entries, pool.map(names, entries)):
            for manager in MANAGERS:
                if check:
                    for n in entry.get("packages", {}).get(manager, []):
                        if n not in found.get(manager, []):
                            print(f"FAIL {entry['id']}: {manager} {n}")
                            bad = 1
                elif found.get(manager):
                    print(entry["id"], manager, ",".join(found[manager]), sep="\t")
    sys.exit(bad)


main()

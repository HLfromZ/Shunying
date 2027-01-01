"""Read-only release preflight. Normal locked/offline builds do not call this."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import tomllib
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]


def read(url):
    with urlopen(Request(url, headers={"User-Agent": "Shunying-release-check"}), timeout=30) as r:
        return r.read()


def latest_crate(name):
    n = len(name)
    if n < 3:
        directory = str(n)
    elif n == 3:
        directory = "3/" + name[0]
    else:
        directory = name[:2] + "/" + name[2:4]
    data = read(f"https://index.crates.io/{directory}/{name}")
    stable = []
    for line in data.splitlines():
        item = json.loads(line)
        version = item["vers"].split("+")[0]
        if not item["yanked"] and "-" not in version:
            stable.append(version)
    return max(stable, key=lambda v: tuple(map(int, v.split("."))))


def direct_versions():
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    app = next(p for p in packages if p["name"] == "shunying" and "source" not in p)
    versions = {}
    for entry in app["dependencies"]:
        name, _, version = entry.partition(" ")
        if not version:
            version = next(p["version"] for p in packages if p["name"] == name)
        versions[name] = version.split("+")[0]
    return versions


def main():
    current = direct_versions()
    workflow = (ROOT / ".github/workflows/check.yml").read_text(encoding="utf-8")
    current["cargo-audit"] = re.search(r"cargo install cargo-audit --locked --version (\S+)", workflow)[1]
    with ThreadPoolExecutor(max_workers=4) as pool:
        latest = dict(zip(current, pool.map(latest_crate, current), strict=True))
    manifest = tomllib.loads(read("https://static.rust-lang.org/dist/channel-rust-stable.toml").decode())
    current["toolchain"] = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    latest["toolchain"] = manifest["pkg"]["rust"]["version"].split()[0]
    for tool in ("rustc", "cargo"):
        current[tool] = subprocess.check_output([tool, "--version"], cwd=ROOT, text=True).split()[1]
        latest[tool] = latest["toolchain"]
    actions = set(re.findall(r"uses: (actions/[\w-]+)@(\S+)", workflow))
    for name, ref in sorted(actions):
        url = "https://api.github.com/repos/" + name
        tag = json.loads(read(url + "/releases/latest"))["tag_name"]
        key = f"{name} ({tag})"
        current[key] = ref
        latest[key] = json.loads(read(url + "/commits/" + tag))["sha"]
    changed = False
    for key in sorted(current):
        line = f"{key} {current[key]}"
        if current[key] != latest[key]:
            line += " -> " + latest[key]
            changed = True
        print(line)
    if changed:
        raise SystemExit("Update the toolchain, manifests, workflow and lockfile before release")


if __name__ == "__main__":
    main()

"""Regenerate or check notices against the exact three-target Cargo resolution."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / "licenses"
TARGETS = {"macOS": "aarch64-apple-darwin", "Windows": "x86_64-pc-windows-msvc",
           "Linux": "x86_64-unknown-linux-gnu"}
PREFIX = ("license", "licence", "copying", "notice", "copyright", "unlicense")
NESTED = {"tracing-core-0.1.36": "src/spin/LICENSE"}


def metadata(target):
    args = ["cargo", "metadata", "--format-version", "1", "--features", "installed",
            "--filter-platform", target, "--locked", "--offline"]
    return json.loads(subprocess.check_output(args, cwd=ROOT))["packages"]


def generate(check):
    rules = json.loads((DEST / "reviewed.json").read_bytes())
    packages, targets, texts = {}, {}, {}
    for name, target in TARGETS.items():
        for item in metadata(target):
            if not item["source"]:
                if item["name"] != "shunying":
                    raise SystemExit("Unreviewed path crate " + item["name"])
                continue
            key = item["name"] + "-" + item["version"]
            if not item["source"].startswith("registry+") or (
                    key in packages and packages[key]["id"] != item["id"]):
                raise SystemExit("Review source of " + key)
            packages[key] = item
            targets.setdefault(key, []).append(name)
    rows = [
        "# Third-party materials", "",
        "Cargo packages for the three desktop targets, including build dependencies. Each row links to "
        "the published version and its notices. Duplicate license files share the same content digest.", "",
        "Where a crate omits the license text at its root, [reviewed mappings](licenses/reviewed.json) "
        "record the specific version, declared license, selected option, source and text digest. "
        "The Apache option uses the standard Apache 2.0 text. The Objective-C bindings also link to "
        "their [workspace notice](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md).", "",
        "**dispatch 0.2.0 (macOS)** is an indirect dependency. The "
        "[crate manifest](https://docs.rs/crate/dispatch/0.2.0/source/Cargo.toml.orig) "
        "names Steven Sheldon and declares MIT. The crate archive lacks a separate license file. "
        "The [supplemental MIT text](licenses/objc2-MIT.txt) comes from the same author's "
        "[Objective-C bindings](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt).", "",
        "Shunying's source tree includes dependency metadata and notices only for this crate. "
        "If you redistribute dispatch source, substantial portions of it, or a binary incorporating it, "
        "verify the applicable copyright and MIT permission notices and include them with that distribution.", "",
        "System frameworks, GTK, libportal, PipeWire, libpulse, X11, Tesseract, FFmpeg, focr and OCR weights are external. See [NOTICE](NOTICE.txt).", "",
        "| Package | Target | Declared license | Notices |", "|---|---|---|---|"]
    for key, item in sorted(packages.items()):
        folder = Path(item["manifest_path"]).parent
        files = sorted((f for f in folder.iterdir() if f.is_file()
                        and f.name.lower().startswith(PREFIX)), key=lambda f: f.name)
        refs = []
        if not files:
            rule = rules.pop(key, None)
            if (not rule or rule["manifest"] != item["license"] or
                    rule["license"] not in item["license"].split(" OR ")):
                raise SystemExit("Missing or stale reviewed license for " + key)
            path = DEST / rule["file"]
            if path.resolve().parent != DEST.resolve() or sha256(path.read_bytes()).hexdigest() != rule["sha256"]:
                raise SystemExit("Changed notice for " + key)
            label = "supplemental MIT" if rule.get("supplemental") else rule["license"]
            refs.append(f"[{label}](licenses/{path.name}) · [basis]({rule['source']})")
            if key.startswith(("objc", "block2-", "dispatch2-")):
                refs.append("[workspace](licenses/objc2-LICENSE.md)")
        if key in NESTED:
            files.append(folder / NESTED[key])
        for file in files:
            data = file.read_bytes()
            digest = sha256(data).hexdigest()[:16]
            if texts.setdefault(digest, data) != data:
                raise SystemExit("Digest collision")
            label = file.relative_to(folder).as_posix()
            refs.append(f"[{label}](licenses/{digest}.txt)")
        link = f"https://crates.io/crates/{item['name']}/{item['version']}"
        rows.append(f"| [{key}]({link}) | {', '.join(targets[key])} | {item['license']} | {' · '.join(refs)} |")
    if rules:
        raise SystemExit("Obsolete mappings: " + str(sorted(rules)))
    outputs = {DEST / (k + ".txt"): data for k, data in texts.items()}
    outputs[ROOT / "THIRD_PARTY.md"] = ("\n".join(rows) + "\n").encode()
    for path, data in outputs.items():
        if check:
            if path.read_bytes() != data:
                raise SystemExit("Regenerate " + path.name)
        else:
            path.write_bytes(data)
    print(len(packages), "components,", len(texts), "bundled texts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    generate(parser.parse_args().check)

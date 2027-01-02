"""Create local, versioned bundles. Does not install or contact a release server."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import zipfile
from build import ROOT, VERSION, build

LABEL = "Shunying-" + VERSION
DOCS = ("LICENSE", "NOTICE.txt", "THIRD_PARTY.md", "PRIVACY.md", "docs/DAILY.md")
MANIFEST = ROOT / "tools/source-files.txt"


def sources():
    names = MANIFEST.read_text(encoding="utf-8").splitlines()
    if names != sorted(set(names)):
        raise SystemExit("Review duplicate or unsorted source entries")
    for name in names:
        path = ROOT / name
        if (not path.is_file() or path.resolve() != path or path.relative_to(ROOT).as_posix() != name
                or ".." in path.parts or "\\" in name or path.relative_to(ROOT).parts[0] in {
                    ".git", "target", "AGENTS.md", ".env"}):
            raise SystemExit("Invalid source entry " + name)
        yield path


def verify(path):
    data = path.read_bytes().lower()
    for prefix in (Path.home(), ROOT):
        for text in (prefix.as_posix(), str(prefix), prefix.as_posix().replace("/", "\\")):
            if len(text) > 3 and any(text.lower().encode(e) in data for e in ("utf-8", "utf-16le")):
                raise SystemExit("Local path in " + path.name)
    if any(x in data for x in (b"-----begin private key-----", b"-----begin openssh private key-----",
                              b"-----begin rsa private key-----")) and path.name != "package.py":
        raise SystemExit("Review private material in " + path.name)


def resources(directory):
    files = [p for p in sources() if p.relative_to(ROOT).parts[0] == "licenses"]
    for path in files + [ROOT / name for name in DOCS]:
        dest = directory / path.relative_to(ROOT)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, dest)
    shutil.copyfile(ROOT / "docs/DAILY.md", directory / "使用说明.md")


def mac_bundle(directory, binary, preview, identifier):
    name = "瞬影实验版" if preview else "瞬影"
    app = directory / (name + ".app")
    mac = app / "Contents/MacOS"
    res = app / "Contents/Resources"
    mac.mkdir(parents=True)
    resources(res)
    shutil.copy2(binary, mac / "Shunying")
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "Shunying.iconset"
        iconset.mkdir()
        subprocess.run(["swift", ROOT / "tools/icon.swift", iconset], check=True)
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", res / "Shunying.icns"], check=True)
    info = dict(CFBundleIdentifier=identifier or ("dev.shunying.lab.preview02" if preview else "dev.shunying.desktop"),
                CFBundleName=name, CFBundleDisplayName=name, CFBundleExecutable="Shunying",
                CFBundlePackageType="APPL", CFBundleIconFile="Shunying.icns", CFBundleVersion=VERSION,
                CFBundleShortVersionString=VERSION, CFBundleGetInfoString=name + " " + VERSION,
                CFBundleDevelopmentRegion="zh_CN", NSHighResolutionCapable=True,
                NSHumanReadableCopyright="Shunying contributors · Apache-2.0",
                LSMinimumSystemVersion="15.0", LSUIElement=True,
                NSScreenCaptureUsageDescription="瞬影需要读取屏幕才能截图、录屏和保留 HDR 高光。",
                NSMicrophoneUsageDescription="开启麦克风录制时，瞬影会把你的声音和视频一起保存。",
                NSAudioCaptureUsageDescription="开启系统声音录制时，瞬影会把本机播放的声音和视频一起保存。")
    (mac.parent / "Info.plist").write_bytes(plistlib.dumps(info))
    subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", app], check=True)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    return app


def package(out, source=False, preview=False, offline=False, identifier=None):
    label = LABEL + ("-preview" if preview else "")
    out.mkdir(parents=True, exist_ok=True)
    if source:
        target = "source"
    elif sys.platform == "darwin":
        target = "macOS-" + os.uname().machine
    elif os.name == "nt":
        target = "Windows-x64"
    else:
        if not sys.platform.startswith("linux") or os.uname().machine != "x86_64":
            raise SystemExit("Build binaries on macOS, Windows or Linux x86_64")
        target = "Linux-x86_64"
    name = f"{label}-{target}.zip"
    final = out / name
    if final.exists():
        raise SystemExit(f"Use a new output folder. Already exists: {final}")
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        stage = Path(tmp) / "stage"
        stage.mkdir()
        if source:
            for path in sources():
                dest = stage / label / path.relative_to(ROOT)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, dest)
        else:
            binary = build(preview=preview, offline=offline)
            if os.name == "nt":
                resources(stage)
                shutil.copy2(binary, stage / "Shunying.exe")
            elif sys.platform.startswith("linux"):
                resources(stage)
                shutil.copy2(binary, stage / "shunying")
                for asset in ("dev.shunying.Shunying.desktop", "dev.shunying.Shunying.svg", "install.sh"):
                    shutil.copy2(ROOT / "linux" / asset, stage / asset)
            else:
                mac_bundle(stage, binary, preview, identifier)
        archive = Path(tmp) / name
        with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as output:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    verify(path)
                    output.write(path, path.relative_to(stage).as_posix())
        with zipfile.ZipFile(archive) as package_file:
            if package_file.testzip():
                raise SystemExit("Archive integrity check failed")
        archive.rename(final)
    digest = hashlib.sha256(final.read_bytes()).hexdigest()
    final.with_suffix(".sha256").write_bytes(f"{digest}  {name}\n".encode())
    print(digest, final)
    return final


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", type=Path, default=ROOT / "target/dist")
    cli.add_argument("--source", action="store_true")
    cli.add_argument("--preview", action="store_true")
    cli.add_argument("--offline", action="store_true")
    cli.add_argument("--identifier", help="Optional local bundle identifier for macOS testing")
    options = cli.parse_args()
    if options.source and (options.identifier or options.preview):
        cli.error("Use --source on its own")
    package(options.out.resolve(), options.source, options.preview, options.offline, options.identifier)

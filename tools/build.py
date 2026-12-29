"""Build the app from this checkout with local paths removed from Rust output."""
import argparse
import os
from pathlib import Path
import subprocess
import shutil
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]


def environment():
    env = os.environ.copy()
    if os.name == "nt" and not env.get("SHUNYING_RC"):
        sdk = Path(env.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Windows Kits/10/bin"
        rc = shutil.which("rc.exe") or next(iter(sorted(sdk.glob("*/x64/rc.exe"), reverse=True)), None)
        if not rc:
            raise SystemExit("Install Windows SDK or provide SHUNYING_RC")
        env["SHUNYING_RC"] = str(rc)
    env.setdefault("CARGO_TARGET_DIR", str(ROOT / "target" / "candidate"))
    env.setdefault("CARGO_BUILD_JOBS", "6")
    env.setdefault("RAYON_NUM_THREADS", "4")
    home = Path.home()
    mappings = {}
    for path, label in [(home, "/user"), (Path(env.get("CARGO_HOME", home / ".cargo")), "/cargo"),
                        (Path(env.get("RUSTUP_HOME", home / ".rustup")), "/rustup"),
                        (ROOT, "/src/shunying"), (Path(env["CARGO_TARGET_DIR"]), "/build")]:
        for p in [path.absolute(), path.resolve()]:
            mappings[str(p)] = label
            mappings[p.as_posix()] = label
            if os.name == "nt":
                mappings[p.as_posix().replace("/",chr(92))] = label
    flags = [f"--remap-path-prefix={p}={label}" for p, label in mappings.items()]
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    return env


def build(test=False, preview=False, offline=False, media=None):
    env = environment()
    args = ["cargo", "test" if test else "build", "--release", "--locked"]
    if not preview:
        args.extend(["--features", "installed"])
    if offline:
        args.append("--offline")
    if test:
        env["SHUNYING_PERF"] = "1"
        if media:
            env["SHUNYING_TEST_MEDIA"] = str(Path(media).absolute())
        args.extend(["--", "--test-threads=1"])
        if media:
            args.append("--include-ignored")
            if os.name == "nt":
                args.extend(["--skip", "hdr_clipboard_roundtrip_isolated"])
    subprocess.run(args, cwd=ROOT, env=env, check=True)
    return Path(env["CARGO_TARGET_DIR"]).resolve() / "release" / ("shunying.exe" if os.name == "nt" else "shunying")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--test", action="store_true")
    cli.add_argument("--media", help="isolated FFmpeg test output folder")
    cli.add_argument("--preview", action="store_true")
    cli.add_argument("--offline", action="store_true")
    opts = cli.parse_args()
    build(opts.test, opts.preview, opts.offline, opts.media)

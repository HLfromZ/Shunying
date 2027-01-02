#!/bin/sh
# Install a built Linux bundle in the current account only.
set -eu
cd "$(dirname "$0")"
prefix="$HOME/.local"
data="${XDG_DATA_HOME:-$prefix/share}"
target="$prefix/lib/shunying"
id=dev.shunying.Shunying
test -f shunying
test -f "$id.desktop"
test -f "$id.svg"
case "$prefix" in *\"*|*%*|*\$*|*\`*|*\\*) echo "Unsupported installation path" >&2;exit 1;; esac
mkdir -p "$prefix/bin" "$prefix/lib" "$data/applications" "$data/icons/hicolor/scalable/apps"
if [ -e "$prefix/bin/shunying" ] && [ "$(readlink "$prefix/bin/shunying" || true)" != "$target/shunying" ];then
    echo "Another program uses $prefix/bin/shunying" >&2
    exit 1
fi
stage=$(mktemp -d "$prefix/lib/shunying-new.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
install -m 755 shunying "$stage/shunying"
cp -R LICENSE NOTICE.txt THIRD_PARTY.md PRIVACY.md licenses docs "$stage/"
"$stage/shunying" --version
if [ -e "$target" ];then
    test -f "$target/shunying"
    backup="$target-backup-$(date +%Y%m%d-%H%M%S)"
    test ! -e "$backup"
    mv "$target" "$backup"
fi
if ! mv "$stage" "$target";then
    if [ -n "${backup:-}" ];then mv "$backup" "$target";fi
    exit 1
fi
ln -sfn "$target/shunying" "$prefix/bin/shunying"
install -m 644 "$id.svg" "$data/icons/hicolor/scalable/apps/$id.svg"
python3 - "$prefix/bin/shunying" "$id.desktop" "$data/applications/$id.desktop" <<'PY'
import os, sys, tempfile
from pathlib import Path
exe,template,dest=map(Path,sys.argv[1:])
text=template.read_text(encoding='utf-8').replace('Exec=shunying ',f'Exec="{exe}" ')
with tempfile.NamedTemporaryFile(dir=dest.parent,delete=False,mode='w',encoding='utf-8') as f:
    f.write(text)
os.replace(f.name,dest)
PY
if command -v update-desktop-database >/dev/null 2>&1;then update-desktop-database "$data/applications";fi

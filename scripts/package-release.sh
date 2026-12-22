#!/usr/bin/env bash
# Collects the release files in out/ after `pnpm tauri build` (see release.yml):
#   selo-windows-x64-setup.exe, selo-windows-x64-portable.zip, SHA256SUMS,
#   release-notes.md and, when the installer is signed, latest.json, which
#   installed copies read to find this release
set -euo pipefail
cd "$(dirname "$0")/.."

release=${1:-target/x86_64-pc-windows-msvc/release}
rm -rf out
mkdir -p out/stage/selo/models

installers=("$release"/bundle/nsis/*-setup.exe)
if [ ${#installers[@]} -ne 1 ] || [ ! -f "${installers[0]}" ]; then
  echo "expected one installer in $release/bundle/nsis" >&2
  exit 1
fi
cp "${installers[0]}" out/selo-windows-x64-setup.exe

cp "$release/selo.exe" src-tauri/windows/*.dll LICENSE THIRD_PARTY_NOTICES.md out/stage/selo/
cp models/*.onnx models/manifest.json out/stage/selo/models/
cp src-tauri/portable.txt out/stage/selo/

# Windows' own tar writes ZIP files; the one in Git Bash does not.
"$(cygpath "$SYSTEMROOT")/System32/tar.exe" -a -c -f out/selo-windows-x64-portable.zip -C out/stage selo
rm -rf out/stage

version=$(node -p "require('./src-tauri/tauri.conf.json').version")
node scripts/release-notes.mjs "$version" > out/release-notes.md
if [ -f "${installers[0]}.sig" ]; then
  VERSION="$version" SIGNATURE="$(cat "${installers[0]}.sig")" node -e '
    const { VERSION: version, SIGNATURE: signature, GITHUB_REPOSITORY: repo = "geonuz/selo" } = process.env
    const url = `https://github.com/${repo}/releases/download/v${version}/selo-windows-x64-setup.exe`
    const notes = require("fs").readFileSync("out/release-notes.md", "utf8")
    const latest = { version, notes, pub_date: new Date().toISOString(), platforms: { "windows-x86_64": { signature, url } } }
    require("fs").writeFileSync("out/latest.json", JSON.stringify(latest, null, 2) + "\n")
  '
fi

cd out
sha256sum selo-windows-x64-setup.exe selo-windows-x64-portable.zip > SHA256SUMS
ls -l

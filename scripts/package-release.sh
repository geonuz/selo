#!/usr/bin/env bash
# Collects the release files in out/ after `pnpm tauri build` (see release.yml):
#   selo-windows-x64-setup.exe, selo-windows-x64-portable.zip, SHA256SUMS,
#   release-notes.md and, when the installer is signed, latest.json, which
#   running copies read to find this release. The ZIP is then signed here, with
#   the same TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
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
  pnpm tauri signer sign --app-version "$version" out/selo-windows-x64-portable.zip > /dev/null
  cp "${installers[0]}.sig" out/selo-windows-x64-setup.exe.sig
  VERSION="$version" node -e '
    const { VERSION: version, GITHUB_REPOSITORY: repo = "geonuz/selo" } = process.env
    const signed = (file) => ({
      signature: require("fs").readFileSync(`out/${file}.sig`, "utf8").trim(),
      url: `https://github.com/${repo}/releases/download/v${version}/${file}`,
    })
    const platforms = {
      "windows-x86_64": signed("selo-windows-x64-setup.exe"),
      "windows-x86_64-portable": signed("selo-windows-x64-portable.zip"),
    }
    const notes = require("fs").readFileSync("out/release-notes.md", "utf8")
    const latest = { version, notes, pub_date: new Date().toISOString(), platforms }
    require("fs").writeFileSync("out/latest.json", JSON.stringify(latest, null, 2) + "\n")
  '
  rm out/*.sig
fi

cd out
sha256sum selo-windows-x64-setup.exe selo-windows-x64-portable.zip > SHA256SUMS
ls -l

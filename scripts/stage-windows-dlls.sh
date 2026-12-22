#!/usr/bin/env bash
# Puts the DLLs selo.exe loads in src-tauri/windows/, for the installer and the
# portable ZIP: DirectML, and the Visual C++ runtime ONNX Runtime links to.
set -euo pipefail
cd "$(dirname "$0")/.."

release=${1:-target/x86_64-pc-windows-msvc/release}
rm -rf src-tauri/windows
mkdir -p src-tauri/windows

directml=$(find "$release" -maxdepth 2 -name DirectML.dll | head -1)
if [ -z "$directml" ]; then echo "DirectML.dll not found in $release" >&2; exit 1; fi
cp -L "$directml" src-tauri/windows/

vswhere="$(cygpath "$(printenv 'ProgramFiles(x86)')")/Microsoft Visual Studio/Installer/vswhere.exe"
msvcp=$("$vswhere" -latest -products '*' -find 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\msvcp140.dll' | tr -d '\r' | sort -V | tail -1)
if [ -z "$msvcp" ]; then echo "Visual C++ redistributable files not found" >&2; exit 1; fi
crt=$(dirname "$(cygpath "$msvcp")")
cp "$crt"/{msvcp140,msvcp140_1,vcruntime140,vcruntime140_1}.dll src-tauri/windows/
ls -l src-tauri/windows

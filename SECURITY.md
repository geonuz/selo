# Security policy

**Please don't open a public issue.** Report the problem privately through
[Security → Report a vulnerability](https://github.com/geonuz/selo/security/advisories/new),
in English or Korean, with:

- the selo version (Settings → About) or the commit you built, and your Windows
  version;
- what an attacker could do, and what they need to do it;
- the steps, or the smallest file that reproduces it.

Don't attach photos you have no right to share. Only the latest release
receives security fixes.

## Scope

In scope, the code of this repository:

- reading untrusted files: folder scan, RAW containers, EXIF, embedded JPEG
  (`crates/cull-decode`);
- what the app writes or moves: sidecars, copies, the rejects folder, ZIP and
  documents (`crates/cull-engine/src/export`, `crates/cull-analysis/src/xmp.rs`);
- the commands open to the interface and the asset protocol scope (`src-tauri`);
- the download and the checksum of the models
  (`crates/cull-engine/src/modelpack`, `crates/cull-ml`);
- the update check and the signature of updates (`src-tauri/src/updates.rs`,
  `src-tauri/src/updates/`);
- the release workflow and the installer.

Out of scope: ONNX Runtime, Tauri, the models and other dependencies (report
them upstream, and tell us if selo is affected), builds made by others, and
attacks that need an already compromised computer.

## 한국어

보안 문제는 공개 이슈로 올리지 말고
[비공개 신고](https://github.com/geonuz/selo/security/advisories/new)로 알려
주세요. 한국어로 적으셔도 됩니다. selo 버전(설정 → 정보)과 Windows 버전, 공격자가
할 수 있는 일, 재현 방법을 함께 적어 주세요. 공유할 권리가 없는 사진은 첨부하지
마세요.

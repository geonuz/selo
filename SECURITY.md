# 보안 정책 · Security policy

## 신고 방법

**공개 이슈로 올리지 마세요.** 저장소의
[Security → Report a vulnerability](https://github.com/geonuz/selo/security/advisories/new)에서
비공개로 알려 주세요.

함께 적어 주시면 좋습니다.

- selo 버전(설정 → 정보) 또는 빌드한 커밋, Windows 버전
- 공격자가 할 수 있는 일과 그에 필요한 조건
- 재현 방법. 파일 때문에 생기는 문제라면 재현되는 가장 작은 파일

공유할 권리가 없는 사진은 첨부하지 마세요. 최신 릴리스만 보안 수정을 받습니다.

## Reporting (English)

Please don't open a public issue. Use
[Report a vulnerability](https://github.com/geonuz/selo/security/advisories/new)
with the version, what an attacker could do, and the steps or the smallest file
that reproduces it. Only the latest release receives security fixes.

## Scope

In scope, the code of this repository:

- reading untrusted files: folder scan, RAW containers, EXIF, embedded JPEG
  (`crates/cull-decode`);
- what the app writes or moves: sidecars, copies, the rejects folder, ZIP and
  documents (`crates/cull-engine/src/export`, `crates/cull-analysis/src/xmp.rs`);
- the commands open to the interface and the asset protocol scope (`src-tauri`);
- the download and the checksum of the models
  (`crates/cull-engine/src/modelpack`, `crates/cull-ml`);
- the release workflow and the installer.

Out of scope: ONNX Runtime, Tauri, the models and other dependencies (report
them upstream, and tell us if selo is affected), builds made by others, and
attacks that need an already compromised computer.

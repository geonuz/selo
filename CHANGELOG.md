# Changelog

## 0.1.1 (2026-12-23)

### Fixed

- The button that starts sorting stayed grey when the AI models took a few
  seconds to load at launch.

<details><summary>한국어</summary>

- 앱을 켤 때 AI 모델을 불러오는 데 몇 초 걸리면 **정리 시작** 버튼이 계속
  꺼져 있던 문제를 고쳤습니다.

</details>

## 0.1.0 (2026-12-23)

The first version, forked from
[Pelli Instant](https://github.com/Synapsr/Pelli-Instant).

### Added

- AI suggestions that match a target number, balanced across the parts of the
  event and its scenes
- Four choices (Selected, Alternative, To review, Rejected) with left-hand
  shortcuts Q, W, E and R
- Choosing with a second person, guided trimming, comparing up to 4 photos and
  a face check for group photos
- Retouching notes, a retouching request (CSV), a contact sheet (HTML), ZIP and
  file name copy
- Korean interface. The installer and the app follow the
  Windows display language.
- An installer, and a portable ZIP that keeps its data next to the app
- Updates from this repository's releases: the installed app and the portable
  one both update themselves

### Changed

- Search understands Korean and many other languages, with SigLIP 2 instead of
  CLIP. The same model scores the aesthetics.
- Both precisions run on the graphics card. With an integrated Radeon 780M,
  Maximum analyses 10 photos a second instead of 2.
- The installer and the ZIP are small: the AI models (854 MB, for both
  precisions) are downloaded once, at the first launch.
- Similar shots are grouped by scene instead of pose.
- Maximum precision and detailed statistics are open to everyone.
- Only Windows x64 is released, and the code for macOS and Linux is gone.

### Removed

- Accounts, payments, usage statistics and gallery uploads

For earlier versions, see the
[Pelli Instant changelog](https://github.com/Synapsr/Pelli-Instant/blob/main/CHANGELOG.md).

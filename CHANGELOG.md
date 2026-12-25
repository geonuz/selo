# Changelog

## 0.1.3 (2026-12-25)

### Added

- Back up your choices: the `⋯` menu saves the decisions, stars, labels, notes
  and votes of a project in one file, and restores them, also after the folder
  moved. selo makes such a backup by itself before it removes or restores a
  project.
- Compare: the arrow keys go from photo to photo, `Q` `W` `E` `R` sort, `A` `D`
  turn the page, `Shift`+`Q` rejects all 4, `Ctrl`+`Z` undoes. A double click (or
  `Space`) shows one photo with its scores and reasons, keeping the changes made
  so far.

### Changed

- Photos open much faster, above all from a NAS: selo shows a screen-size copy
  prepared in advance and reads the original only when you zoom in.
- Guided trimming works on the tab you are in, whatever the target number.
- Stars and labels no longer move to the next photo.
- `C` compares similar or selected photos only, no longer two unrelated ones.
- The number of similar photos is shown on stacks only, and no longer counts as
  a reason in To review and Rejected.
- Messages appear at the top, off the filmstrip.
- The app no longer assumes that you are sending photos to a studio. Retouching
  notes are now simply notes, and the retouching request is a photo list for
  Excel, `selo-photo-list.csv` (it was `selo-retouch-order.csv`).

### Fixed

- After a click on a decision in Compare, the arrow keys work again.
- Removing a project now says that your choices go with it.

<details><summary>한국어</summary>

- 작업 백업: `⋯` 메뉴에서 분류·별점·태그·메모·투표를 파일 하나로 저장하고
  되살릴 수 있습니다. 폴더를 옮긴 뒤에도 됩니다. 작업을 제거하거나 되살리기
  전에는 자동으로도 백업합니다.
- 비교 화면: 방향키로 사진 이동, `Q` `W` `E` `R`로 분류, `A` `D`로 이전/다음
  4장, `Shift`+`Q`로 4장 모두 제외, `Ctrl`+`Z`로 되돌리기. 더블클릭(또는
  `Space`)하면 지금까지의 변경을 그대로 둔 채 한 장의 점수와 이유를 봅니다.
- 사진이 훨씬 빨리 열립니다. 특히 NAS에서 차이가 큽니다. 화면 크기의 사본을
  미리 만들어 보여 주고, 확대할 때만 원본을 읽습니다.
- 집중 선별은 목표 장수와 상관없이 지금 보는 탭의 사진으로 합니다.
- 별점과 태그를 매겨도 다음 사진으로 넘어가지 않습니다.
- `C`는 비슷한 컷이나 직접 고른 사진만 비교합니다.
- 비슷한 컷의 수는 묶음에만 표시하고, 보류·제외 탭의 사유에서 뺐습니다.
- 알림이 필름스트립을 가리지 않게 위쪽에 나타납니다.
- 스튜디오에 보정을 맡기는 상황만 가정하던 문구를 고쳤습니다. ‘보정 요청
  메모’는 ‘메모’로, ‘보정 요청서’는 ‘엑셀용 사진 목록’으로 바뀌었고, 파일
  이름도 `selo-retouch-order.csv`에서 `selo-photo-list.csv`로 바뀌었습니다.
- 비교 화면에서 분류 버튼을 누른 뒤에도 방향키가 제대로 움직입니다.
- 작업을 제거하면 직접 정한 내용도 지워진다는 점을 안내합니다.

</details>

## 0.1.2 (2026-12-24)

### Changed

- Similar photos are suggested once: when the same scene was photographed again
  later, its other takes only fill the places that different photos leave empty.
- Animations are smoother while the graphics card analyses the photos.

### Fixed

- Looking for updates tries again when the connection fails for a moment.

<details><summary>한국어</summary>

- 비슷한 사진은 한 장만 추천합니다. 같은 장면을 나중에 다시 찍었다면, 서로 다른
  사진만으로 목표 장수를 채울 수 없을 때만 나머지를 추천합니다.
- 그래픽카드로 사진을 분석하는 동안에도 애니메이션이 더 부드럽습니다.
- 업데이트 확인 중 연결이 잠깐 실패하면 다시 시도합니다.

</details>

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

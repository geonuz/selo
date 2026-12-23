<h1 align="center">
  <img src="public/icon.svg" width="88" alt=""><br>
  selo
</h1>

<h3 align="center">수천 장의 행사 사진에서, 보정 맡길 몇십 장만.</h3>

<p align="center">
결혼식·돌잔치·가족 행사 원본에서 보정 의뢰할 사진을 고르는 Windows용 무료 오픈소스 앱
</p>

<p align="center"><a href="README.md">English</a> · <b>한국어</b></p>

<p align="center">
  <a href="#지원-환경">지원 환경</a> ·
  <a href="#설치">설치</a> ·
  <a href="#이렇게-씁니다">사용법</a> ·
  <a href="#기능">기능</a> ·
  <a href="#단축키">단축키</a> ·
  <a href="#안전과-개인정보">안전과 개인정보</a> ·
  <a href="#자주-묻는-질문">FAQ</a> ·
  <a href="#도움과-참여">도움과 참여</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/AI-100%25%20local-dfa24e" alt="AI 100% 로컬 실행">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT 라이선스"></a>
</p>

**selo는 작가에게 받은 원본 1,000\~5,000장 중에서 보정할 30\~80장을 고르는 일을 돕습니다.** 흔들리거나 초점이 나간 사진, 똑같은 연사를 AI가 먼저 걸러 내고, 정해진 매수에 맞춰 후보를 제안합니다. 최종 선택은 언제나 사람이 합니다. 계정도, 결제도, 업로드도 없습니다.

![비슷한 컷을 묶고 두 사람의 의견을 함께 보여 주는 선별 화면](docs/images/ko/review.webp)

<p align="center"><sub>화면 속 사진은 누구나 쓸 수 있는 공개 사진(CC0)입니다. <a href="src/lib/api/mock/photos/CREDITS.md">출처</a></sub></p>

## 지원 환경

- **운영체제**: Windows 10, 11 (x64)
- **메모리**: 8 GB 이상
- **디스크**: 약 1 GB(AI 모델 854 MB 포함)와 미리보기 공간
- **그래픽**: 없어도 됩니다. NVIDIA·AMD·Intel의 DirectX 12 GPU(내장 그래픽 포함)가 있으면 분석이 4\~7배 빨라집니다(DirectML).
- **사진**: JPEG, PNG, TIFF, 카메라 RAW (CR2 · CR3 · NEF · ARW · RAF · ORF · RW2 · DNG · PEF · SRW 등)
- **언어**: 한국어, 영어

> [!NOTE]
> HEIC/HEIF 사진과 HDR PQ로 찍은 Canon CR3는 아직 읽지 못합니다. macOS와 Linux는 배포하지 않습니다.

## 설치

[Releases](https://github.com/geonuz/selo/releases)에서 하나를 골라 받습니다. 기능은 같습니다.

| | 설치 버전 | 포터블 버전 |
| --- | --- | --- |
| 파일 | `selo-windows-x64-setup.exe` | `selo-windows-x64-portable.zip` |
| 시작 | 실행해 설치 | 압축을 모두 푼 뒤 `selo\selo.exe` 실행 |
| 데이터 위치 | Windows 사용자 폴더 | 압축을 푼 `selo\data` 폴더 |
| 새 버전 | 알림에서 수락하면 자동 설치 | 알림에서 수락하면 같은 폴더에서 자동 교체 (`data`는 유지) |
| 이런 경우 | 한 PC에서 계속 쓸 때 | 설치 없이 쓰거나 USB에 담아 다닐 때 |

코드 서명이 없어 Windows SmartScreen이 막을 수 있습니다. 함께 올라온 `SHA256SUMS`로 파일을 확인한 뒤 **추가 정보 → 실행**을 누릅니다. selo가 열리면 원본 폴더를 창에 끌어다 놓습니다.

처음 실행할 때 AI 모델(854 MB)을 GitHub에서 한 번 받습니다. 일시 중지할 수 있고, 멈춘 곳부터 이어 받습니다. 그다음부터는 인터넷 없이 쓸 수 있으며, 앱을 업데이트해도 바뀐 모델만 받습니다. 새 버전은 실행할 때와 6시간마다 GitHub에서 확인하며, 수락하기 전에는 설치하지 않습니다.

Windows 표시 언어가 한국어면 설치 프로그램과 앱이 한국어로, 그 밖에는 영어로 나옵니다. 언어는 앱의 **설정 › 화면 › 언어**에서 언제든 바꿀 수 있습니다.

> [!NOTE]
> 포터블 버전은 `Program Files`처럼 쓰기가 막힌 폴더에서는 실행되지 않습니다. 또 Microsoft Edge WebView2 런타임이 필요한데, Windows 11에는 들어 있고 Windows 10에 없다면 [Microsoft에서 받아](https://developer.microsoft.com/microsoft-edge/webview2/) 설치하세요. 설치 버전은 자동으로 설치합니다.

<details>
<summary><b>파일이 저장되는 곳</b></summary>

| 무엇 | 어디 |
| --- | --- |
| 작업 목록, 내 선택, 메모 | `%APPDATA%\app.selo.desktop\library.sqlite` |
| AI 모델 | `%APPDATA%\app.selo.desktop\models\` |
| 미리보기 캐시 (비워도 안전) | `%LOCALAPPDATA%\app.selo.desktop\previews\` |
| 로그 (사진·폴더 이름 없음) | `%LOCALAPPDATA%\app.selo.desktop\logs\` |

포터블 버전은 모두 `selo\data\` 안에 저장합니다. 두 버전의 작업 목록은 서로 공유되지 않습니다.

</details>

## 이렇게 씁니다

1. **폴더를 놓습니다.** RAW와 JPEG 짝은 사진 한 장으로 합쳐집니다.
2. **목표 매수를 정합니다.** 예를 들어 50장. AI가 행사의 각 구간과 다양한 장면이 고루 남도록 제안을 맞춥니다.
3. **확인하며 고칩니다.** 모든 사진은 `선택` `후보` `보류` `제외` 중 하나입니다. 내가 정한 사진은 AI가 다시 바꾸지 않습니다.
4. **작가에게 보냅니다.** 파일명 목록을 복사하거나, 보정 메모가 담긴 요청서를 만듭니다.

| 크게 보기 | 나란히 비교 |
| --- | --- |
| ![점수와 보정 메모가 있는 크게 보기](docs/images/ko/loupe.webp) | ![같은 배율로 맞춘 비교 화면](docs/images/ko/compare.webp) |

## 기능

| | |
| --- | --- |
| **자동 정리** | 초점 나감, 흔들림, 눈 감음, 어두움·밝음, 비슷한 컷, 완전 중복 |
| **고르기** | 목표 매수, 집중 선별, 나란히 비교, 단체사진 얼굴 점검, 한국어 검색 |
| **함께 고르기** | 한 PC에서 두 사람이 번갈아 의견을 남기고, 둘 다 고른 사진을 한 번에 반영 |
| **보내기** | 파일명 복사, 보정 요청서(CSV), 인쇄용 시트(HTML), ZIP, 폴더 복사, Lightroom XMP |

<details>
<summary><b>자동 정리</b></summary>

- **보정으로 살릴 수 있는가**를 기준으로 봅니다. 어둡거나 밝은 사진은 `보정 가능`, 초점이 나가거나 흔들리거나 눈을 감은 사진은 `보정 불가`로 구분해 보여 줍니다.
- 얼굴이 있으면 **눈의 초점**으로 판단합니다. 배경이 흐린 인물 사진을 흐린 사진으로 오해하지 않습니다.
- 비슷한 컷은 한 묶음으로 쌓고, 가장 좋은 컷을 앞에 둡니다. 거의 비슷하게 좋은 컷은 `후보`로 남깁니다.
- 기준(엄격하게 · 균형 있게 · 느슨하게)과 검사 항목은 언제든 바꿀 수 있고, 다시 분석하지 않고 바로 반영됩니다.
- 판정마다 이유와 점수가 함께 나옵니다. 전체 규칙은 [판정 규칙](crates/cull-analysis/README.md)에 있습니다.

</details>

<details>
<summary><b>고르기</b></summary>

- **목표 매수**: 고른 장수, 부족하거나 넘친 장수를 늘 보여 줍니다.
- **집중 선별**: 목표를 넘기면 넘친 만큼 덜어 내고, 모자라면 후보에서 올리도록 비교 화면을 이어서 띄웁니다.
- **나란히 비교**: 최대 4장을 같은 배율로 놓고 봅니다. 얼굴 확대도 함께 움직입니다.
- **단체사진 얼굴 점검**: 사진 속 얼굴을 모두 잘라 눈 감은 얼굴, 흐린 얼굴부터 보여 줍니다.
- **한국어 검색**: “신부 부케”, “돌잡이”, “빨간 한복”처럼 찾습니다. 영어로 찾아도 됩니다.
- **보정 메모**: 사진마다 `팔뚝·얼굴선 정리`, `배경 사람 제거` 같은 요청을 적습니다.

</details>

<details>
<summary><b>보내기</b></summary>

- **파일명 복사**: 카카오톡이나 메일에 바로 붙여 넣습니다. 확장자와 메모는 넣거나 뺄 수 있습니다.
- **보정 요청서** `selo-retouch-order.csv`: 엑셀에서 바로 열립니다.
- **셀렉 시트** `selo-contact-sheet.html`: 썸네일과 메모가 담긴 한 장짜리 문서로, 브라우저에서 PDF로 저장할 수 있습니다.
- **ZIP** `selo-selected.zip`, **파일명 목록** `selo-selection.txt`, **폴더로 복사**.
- **전문가용**: Lightroom이 읽는 별점·라벨·깃발을 RAW 옆 `.xmp`에 쓰고, 제외한 사진을 `_selo_rejected` 폴더로 옮깁니다.

</details>

<details>
<summary><b>AI 정밀도</b></summary>

| | 표준 | 최고 정밀도 |
| --- | --- | --- |
| GPU가 있을 때 속도 | 초당 약 25장 | 초당 약 10장 |
| GPU가 없을 때 속도 | 초당 약 6장 | 초당 약 1.5장 |
| 더 잘하는 것 | 일상적인 행사 사진 | 단체사진의 작은 얼굴, 연사 구분, 뒷모습 |

두 모드는 같은 모델 파일을 쓰므로 **설정 › AI 분석**에서 언제든 바꿀 수 있습니다. 속도는 Ryzen 7 노트북의 내장 그래픽(Radeon 780M)에서 2400만 화소 사진으로 쟀습니다.

모델 목록과 변환 모델을 직접 만드는 방법은 [모델 문서](docs/models.md)에 있습니다.

</details>

## 단축키

왼손 네 키로 분류하고, 방향키는 사진을 넘길 때만 씁니다. 앱에서 `?`를 누르면 전체 목록이 나옵니다.

| 키 | 동작 | 키 | 동작 |
| --- | --- | --- | --- |
| `Q` | 제외 | `←` `→` | 이전 / 다음 사진 |
| `W` | 보류 | `Alt`+`←` `→` | 비슷한 컷 묶음 안에서 이동 |
| `E` | 후보 | `Space` | 크게 보기 |
| `R` | 선택 | `Z`, `+` `-` | 확대 / 축소 |
| `U` | 표시 해제 | `F` | 전체 화면 |
| `S` | 이 연사에서 현재 사진만 선택 | `C` | 나란히 비교 |
| `0`~`5` | 별점 | `G` | 비슷한 컷 펼치기 |
| `6`~`9` | 빨강·노랑·초록·파랑 태그 | `Ctrl`+`F` | 검색 |
| `Ctrl`+`Z` | 되돌리기 | `Ctrl`+`E` | 내보내기 |

**비교 화면**에서는 `1`~`4`를 짧게 눌러 그 사진의 분류를 차례로 바꾸고, 길게 눌러 십자 메뉴를 엽니다.
**함께 선별**에서는 `Y` 선택 의견, `N` 제외 의견, `Tab` 참여자 전환입니다.

## 안전과 개인정보

- **사진은 PC를 떠나지 않습니다.** 분석, 검색, 통계를 모두 PC 안에서 처리합니다. 계정, 사용 통계 전송, 광고가 없습니다.
- **인터넷은 새 버전을 확인할 때와 업데이트·AI 모델을 받을 때만 씁니다.** 접속하는 곳은 GitHub입니다. 업데이트는 selo의 서명을, 모델은 SHA-256을 확인합니다. 환경 변수 `SELO_DISABLE_UPDATER=1`을 설정하면 업데이트를 확인하지 않습니다.
- **원본의 내용을 바꾸지 않습니다.** 원본 폴더에 새로 쓰는 것은 내보내기에서 직접 고른 파일(목록, CSV, 시트, `.xmp`)뿐입니다.
- **아무것도 삭제하지 않습니다.** 제외한 사진도 그대로 있습니다. ‘따로 빼두기’를 켰을 때만 하위 폴더로 옮기고, 같은 이름의 파일을 덮어쓰지 않습니다.
- **얼굴을 찾지만 누구인지 알아보지 않습니다.** 얼굴의 위치, 초점, 눈이 떠 있는지만 봅니다.

> [!WARNING]
> AI 판정은 틀릴 수 있습니다. 보정을 의뢰하기 전에 `보류`와 `제외`를 한 번 훑어보고, 원본은 따로 백업해 두세요.

## 자주 묻는 질문

<details>
<summary><b>정말 무료인가요?</b></summary>

네. 유료 기능이 없고, 최고 정밀도와 검색도 제한 없이 씁니다. MIT 라이선스라 고쳐 쓰거나 재배포할 수도 있습니다.

</details>

<details>
<summary><b>AI가 좋은 사진을 제외하면 어떻게 하나요?</b></summary>

`제외` 탭에서 `R`을 누르면 선택으로 돌아옵니다. 자주 그렇다면 강도를 ‘느슨하게’로 바꾸거나 해당 검사를 끄세요. 직접 정한 사진은 기준을 바꿔도 그대로입니다.

</details>

<details>
<summary><b>폴더를 옮기거나 사진을 지우면 선택이 사라지나요?</b></summary>

선택은 selo의 작업 목록에 저장되며, 폴더 안에서의 위치로 사진을 구분합니다. 사진이 잠시 없어져도 선택은 남아 있다가 같은 자리에 돌아오면 다시 나타납니다. 폴더 자체를 옮기면 새 작업으로 열립니다.

</details>

<details>
<summary><b>목록에서 작업을 지우면 사진도 지워지나요?</b></summary>

아니요. selo 안의 분석 결과와 선택만 지워지고 사진 파일은 그대로입니다.

</details>

## 도움과 참여

- **버그와 제안**: [Issues](https://github.com/geonuz/selo/issues). selo 버전, Windows 버전, 카메라와 파일 형식을 함께 적어 주세요. 다른 사람이 나온 사진은 동의 없이 올리지 마세요.
- **보안 문제**: 공개 이슈 대신 [보안 정책](SECURITY.md)을 따라 주세요.
- **개발 참여**: 빌드와 테스트는 [CONTRIBUTING.md](CONTRIBUTING.md), 구조는 [docs/architecture.md](docs/architecture.md)에 있습니다.

## 만든 사람들

selo는 [Synapsr](https://github.com/Synapsr)의 [**Pelli Instant**](https://github.com/Synapsr/Pelli-Instant)에서 출발했습니다. RAW 해독, 사진 측정, 분석 엔진의 바탕이 그 작업입니다. selo는 여기서 계정·결제·원격 전송을 걷어 내고, 전문 작가용 선별 도구를 보정 사진을 고르는 일반인의 흐름에 맞게 다시 만들었습니다. Synapsr가 운영하거나 보증하는 앱은 아닙니다.

AI 모델과 라이브러리의 출처와 라이선스는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있습니다.

<p align="center"><sub><a href="LICENSE">MIT License</a> · Copyright © 2026 Synapsr, selo contributors</sub></p>

# selo

**결혼·돌잔치·가족 행사 원본 사진에서 보정 의뢰용 베스트 컷을 빠르게 고르는 오픈소스 로컬 AI 사진 셀렉터**  
*(Open-source local AI photo selector for wedding, birthday, and family event retouching picks — MIT License)*

> **지원 플랫폼 / Supported Release Target**: **Windows 10/11 (x64)**  
> *(macOS 빌드/테스트 환경이 없어 공식 릴리즈는 Windows x64만 제공합니다. 소스 코드는 크로스플랫폼 Tauri 2 + Rust 기반이므로 macOS에서도 직접 빌드는 가능합니다.)*

`selo`는 [Synapsr/Pelli-Instant](https://github.com/Synapsr/Pelli-Instant) (MIT)를 기반으로 포크하여, 계정·결제·클라우드·텔레메트리를 완전히 제거하고 **전문 작가가 아닌 일반인이 수천 장의 원본 중 보정 의뢰할 제한된 매수(예: 50~80장)를 빠르고 정확하게 고르는 경험**에 집중해 재설계한 오픈소스 데스크톱 앱입니다.

---

## 주요 기능

### 1. 100% 로컬 · 오프라인 오픈소스 AI
- 모든 사진 분석과 검색은 내 PC(ONNX Runtime / DirectML GPU / CPU)에서 로컬로 처리됩니다.
- 회원가입, 로그인, 결제, 외부 서버 전송, 텔레메트리가 전혀 없습니다.
- **모든 로컬 AI 기능 무료 개방**: 최고 정밀도(Maximum), 자연어 AI 검색, 로컬 상세 통계 모두 제한 없이 사용할 수 있습니다.
- **PC 사양별 정밀도 가이드**: 시스템 RAM과 CPU 코어를 자동 확인해 권장 모드를 안내하되, 저사양 PC에서도 사용자가 원하면 최고 정밀도(Maximum) 실행을 허용합니다.

### 2. 보정 의뢰 중심 셀렉 워크플로우
- **목표 매수(Quota) 게이지**: 행사 유형(일반 / 웨딩 / 돌잔치)과 목표 보정 매수(예: 60장 + 예비 5장)를 설정하고 실시간 진행률과 초과/부족 매수를 확인합니다.
- **3단계 깔때기 셀렉**: `전체 → 1차 찜(H) → 최종 확정(K)` 흐름으로 수천 장을 부담 없이 압축합니다.
- **보정 가능 / 보정 불가 안내**: 어두움·노출 과다처럼 스튜디오 보정으로 살릴 수 있는 컷과 흔들림·초점 나감·눈 감음처럼 복구가 어려운 컷을 구분해 표시합니다.
- **사진별 보정 요청 메모**: 5종 퀵 프리셋(`피부 톤 보정`, `배경 사람 지우기`, `팔뚝/턱선 정리`, `드레스/한복 주름`, `밝기/색감 보정`)과 자유 메모를 사진마다 기록합니다.
- **스튜디오 전달용 원클릭 내보내기**:
  - 카카오톡·이메일 붙여넣기용 **파일명 목록 원클릭 복사** (줄바꿈/쉼표, 확장자, 보정 메모 포함 토글)
  - 엑셀 호환(UTF-8 BOM) **보정 요청서 CSV** (`selo-retouch-order.csv`)
  - 인쇄·PDF 저장 가능한 **HTML 컨택트 시트** (`selo-contact-sheet.html`)
  - RAW / JPEG 포함 여부를 선택할 수 있는 **무손실 ZIP 묶음** (`selo-selected.zip`)

### 3. 행사 사진 특화 협업 & 빠른 검수
- **자동 타임라인 챕터 & 구간 밸런스 바**: 촬영 시간 간격으로 행사를 자동 분할(예: 신부대기실 · 본식 · 원판 / 가족촬영 · 돌잡이 · 스냅)하고, 0장 선택된 누락 구간을 경고합니다.
- **2인 공동 셀렉 모드 (신부/신랑 · 엄마/아빠)**: 한 PC에서 번갈아 `Y(픽)` / `V(비토)` / `W(전환)`로 투표하고, `둘 다 픽` 필터와 원클릭 `둘 다 픽 → 최종 확정` 일괄 승격을 지원합니다.
- **연사 월드컵 (Burst World-Cup)**: 비슷한 연사 묶음을 2~4장 나란히 띄워 얼굴 줌 동기화로 비교하고 `1–4` 키 한 번으로 베스트 컷 선택 + 다음 묶음 자동 이동.
- **원판/단체사진 얼굴 일괄 검수**: 사진 속 모든 얼굴을 눈 감음·초점 흐림 우선으로 한 화면에 띄워 3초 만에 확인하고, 클릭 시 해당 얼굴로 즉시 100% 확대합니다.
- **한국어 웨딩·돌잔치 AI 검색**: “신부 부케”, “신부대기실”, “원판사진”, “돌잡이 아기”, “빨간 한복” 등 한국어 자연어 검색 지원.

---

## 주요 단축키

| 단축키 | 동작 |
| --- | --- |
| `↑` / `P` | 사진 유지 (Pick) |
| `↓` / `X` | 사진 제외 (Reject) |
| `H` | 1차 찜 토글 (Shortlist) |
| `K` | 최종 확정 토글 (Final) |
| `Y` / `V` / `W` | 2인 공동 셀렉 모드에서 픽 / 비토 / 리뷰어 전환 |
| `C` | 연사 비교 / 월드컵 보기 (`1`~`4`로 우승 컷 선택) |
| `Space` / `Enter` | 루페(확대) 보기 |
| `Z` | 얼굴 / 100% 확대 토글 |
| `Ctrl + F` | AI 자연어 검색 |
| `Ctrl + E` | 스튜디오 전달용 내보내기 |

---

## 개발 환경 및 로컬 실행 (Windows)

필수 도구: [Rust (rustup)](https://rustup.rs) (`rust-toolchain.toml` 자동 적용), Node.js 22+, pnpm 10+

```powershell
# 1. 프론트엔드 의존성 설치
pnpm install

# 2. 브라우저 Mock 모드로 UI 빠르게 실행 (Rust 빌드 없이)
pnpm dev

# 3. 기본 AI 모델 다운로드 (Standard)
pnpm models

# 4. Tauri 데스크톱 앱 실행 (Windows)
pnpm app

# 5. 전체 테스트 및 타입/빌드 검증
pnpm typecheck
pnpm test
pnpm build
cargo test --workspace
```

### 변환 모델(ONNX) 직접 재현 생성

오픈소스 원천(Apache-2.0 / MIT) 가중치에서 변환 ONNX 모델을 직접 생성하려면(Python 3.11/3.12 권장):

```powershell
pip install -r scripts/export-models.requirements.txt
python scripts/export-models.py --target all --out-dir models --update-manifest
```

자체 호스팅 모델 미러를 사용할 경우 환경 변수 `SELO_MODELS_BASE_URL`을 지정할 수 있습니다.

---

## License & Attribution

Licensed under the [MIT License](LICENSE).  
Forked from [Synapsr/Pelli-Instant](https://github.com/Synapsr/Pelli-Instant) (`Copyright (c) 2026 Synapsr`).  
See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party libraries and open-source AI model attributions.

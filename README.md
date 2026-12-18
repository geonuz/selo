# selo

**결혼·돌잔치·행사 원본 사진에서 보정 의뢰용 베스트 컷을 빠르게 고르는 오픈소스 로컬 AI 사진 셀렉터**  
*(Open-source local AI photo selector for wedding, birthday, and event retouching picks — MIT License)*

`selo`는 [Synapsr/Pelli-Instant](https://github.com/Synapsr/Pelli-Instant) (MIT)를 기반으로 포크하여, 전문 작가용 클라우드·결제·텔레메트리 요소를 완전히 걷어내고 **일반인이 수천 장의 원본 사진 중 보정 의뢰할 제한된 매수를 고르는 워크플로우**에 초점을 맞춰 개량 중인 오픈소스 데스크톱 앱입니다.

---

## 주요 특징 (Phase 1 완료 기준)

- **100% 로컬 · 오프라인 처리**: 모든 AI 분석은 내 컴퓨터(ONNX Runtime / DirectML / CPU)에서 실행됩니다. 회원가입, 로그인, 텔레메트리, 외부 서버 전송이 전혀 없습니다.
- **모든 로컬 AI 기능 무료 개방**:
  - **한국어 UI & 한국어 행사 AI 검색**: “신부 부케”, “신부대기실”, “원판사진”, “돌잡이 아기”, “빨간 한복” 등 한국 웨딩·돌잔치 표현으로 자연어 검색 지원
  - **사양별 정밀도 가이드 + 최고 정밀도(Maximum) 허용**: 내 PC의 메모리·CPU 코어를 자동 확인해 권장 모드를 안내하며, 원할 경우 누구나 최고 정밀도 팩(RetinaFace R50, DINOv2, CLIP ViT-L/14, RF-DETR-Seg Small)을 사용할 수 있습니다.
  - **로컬 상세 통계**: 선택 비율, 제외 사유, 연사 묶음, 카메라별 통계를 로컬 DB에서만 계산합니다.
- **오픈소스 모델 자립화**: 모든 AI 모델은 MIT / Apache-2.0 원천 라이선스이며, 변환이 필요한 3종 모델(MediaPipe Face Blendshapes V2, RetinaFace ResNet-50, RF-DETR-Seg Small)은 [`scripts/export-models.py`](scripts/export-models.py)로 공식 원천 가중치에서 직접 재현 가능합니다.

---

## 개발 환경 및 실행

필요 도구: [Rust (rustup)](https://rustup.rs) (`rust-toolchain.toml` 자동 적용), Node.js 22+, pnpm 10+

```sh
# 1. 프론트엔드 의존성 설치
pnpm install

# 2. 브라우저 Mock 모드로 UI 빠르게 실행 (Rust 빌드 없이)
pnpm dev

# 3. 기본 AI 모델 다운로드 (Standard)
pnpm models

# 4. Tauri 데스크톱 앱 실행
pnpm app
```

### 변환 모델(ONNX) 직접 생성

원천 오픈소스(Apache-2.0 / MIT) 가중치에서 직접 ONNX 모델을 생성하려면:

```sh
pip install -r scripts/export-models.requirements.txt
python scripts/export-models.py --target all --out-dir models --update-manifest
```

자체 호스팅 모델 미러를 사용할 경우 환경 변수 `SELO_MODELS_BASE_URL`을 지정할 수 있습니다.

---

## 로드맵

- [x] **Phase 1**: Pelli-Instant MIT 포크, `selo` 리브랜딩, 계정/결제/텔레메트리 제거, AI 검색·통계·Maximum 모델 개방, 사양별 정밀도 안내, 재현 가능 ONNX 변환 스크립트, 한국어 UI & 행사 검색 사전
- [ ] **Phase 2**: 목표 보정 매수(Quota) 게이지, 3단계 깔때기(AI 정리 → 찜 → 최종 확정), 보정 가능/불가 안내, 사진별 보정 요청 메모 & 스튜디오 전달용 내보내기(파일명 복사, CSV/PDF 시트, ZIP)
- [ ] **Phase 3**: EXIF+CLIP 자동 타임라인 챕터링 & 구간별 밸런스, 2인 공동 셀렉(신랑/신부 합의), 연사 월드컵 & 원판사진 얼굴 일괄 검수
- [ ] **Phase 4**: Windows/macOS 오픈소스 릴리즈 패키징 및 모델 릴리즈 호스팅

---

## License & Attribution

Licensed under the [MIT License](LICENSE).  
Forked from [Synapsr/Pelli-Instant](https://github.com/Synapsr/Pelli-Instant) (`Copyright (c) 2026 Synapsr`).  
See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party library and open-source AI model attributions.

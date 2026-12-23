# Third-Party Notices

`selo` is licensed under the MIT License and builds on the work of the open-source community.

## Upstream Project

- **Pelli Instant** — Copyright (c) 2026 Synapsr — MIT License  
  https://github.com/Synapsr/Pelli-Instant

## Open-Source AI Models

Sources, sizes and checksums are in `models/manifest.json`.

| Model | Authors | Licence |
| --- | --- | --- |
| [YuNet](https://github.com/opencv/opencv_zoo) | Shiqi Yu and OpenCV Zoo | MIT |
| [MediaPipe Face Mesh V2](https://github.com/google-ai-edge/mediapipe) | Google; ONNX conversion by PINTO0309 | Apache-2.0 |
| [MediaPipe Face Blendshapes V2](https://github.com/google-ai-edge/mediapipe) | Google; ONNX mirrored by fernandotonon | Apache-2.0 |
| [SigLIP 2 ViT-B/16-224](https://huggingface.co/google/siglip2-base-patch16-224) | Google; ONNX conversion by onnx-community | Apache-2.0 |
| [LAION-Aesthetics Predictor V2](https://github.com/christophschuhmann/improved-aesthetic-predictor) | Christoph Schuhmann | Apache-2.0 |
| [DINOv2 ViT-B/14](https://github.com/facebookresearch/dinov2) | Meta AI; ONNX conversion by onnx-community | Apache-2.0 |
| [RF-DETR-Seg Small](https://github.com/roboflow/rf-detr) | Roboflow | Apache-2.0 |
| [RetinaFace ResNet-50](https://github.com/biubug6/Pytorch_Retinaface) | biubug6 | MIT |

Changes made to these files (`scripts/export-models.py`): RF-DETR-Seg and
RetinaFace are exported to ONNX, they and DINOv2 have their weights stored in
fp16, and the word table of the SigLIP 2 text model is stored in int8. The LAION
V2 predictor itself is not shipped: it taught the aesthetic score of selo
(`scripts/siglip-constants.py`), on the photos of
[Crossmodal-3600](https://google.github.io/crossmodal-3600/) (CC BY).

## Core Libraries & Tooling

- **Tauri** — MIT / Apache-2.0 License — https://tauri.app
- **ONNX Runtime (`ort`)** — MIT / Apache-2.0 License — https://onnxruntime.ai
- **React & Framer Motion** — MIT License
- **HeroUI & Tailwind CSS** — MIT License
- **jpeg-encoder** — MIT / Apache-2.0 and IJG License. This software is based in part on the work of the Independent JPEG Group.
- **Lucide Icons** — ISC License
- **Cabinet Grotesk Font** — Indian Type Foundry (ITF Free Font License)
- **Onboarding Sample Photos** — See `src/assets/onboarding/CREDITS.md`
- **Demo Photos** (browser version, not in the app) — CC0, see `src/lib/api/mock/photos/CREDITS.md`

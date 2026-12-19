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
| [CLIP ViT-B/32, ViT-L/14](https://github.com/openai/CLIP) | OpenAI; ONNX conversion by Xenova | MIT |
| [LAION-Aesthetics Predictor V1](https://github.com/LAION-AI/aesthetic-predictor) | LAION AI | MIT |
| [LAION-Aesthetics Predictor V2](https://github.com/christophschuhmann/improved-aesthetic-predictor) | Christoph Schuhmann | Apache-2.0 |
| [DINOv2 ViT-B/14](https://github.com/facebookresearch/dinov2) | Meta AI; ONNX conversion by onnx-community | Apache-2.0 |
| [RF-DETR-Seg Small](https://github.com/roboflow/rf-detr) | Roboflow | Apache-2.0 |
| [RetinaFace ResNet-50](https://github.com/biubug6/Pytorch_Retinaface) | biubug6 | MIT |

Changes made to these files: RF-DETR-Seg and RetinaFace are exported to ONNX
with their weights stored in fp16 (`scripts/export-models.py`); the LAION V2
head is collapsed into one linear map.

## Core Libraries & Tooling

- **Tauri** — MIT / Apache-2.0 License — https://tauri.app
- **ONNX Runtime (`ort`)** — MIT / Apache-2.0 License — https://onnxruntime.ai
- **React & Framer Motion** — MIT License
- **HeroUI & Tailwind CSS** — MIT License
- **jpeg-encoder** — MIT / Apache-2.0 and IJG License. This software is based in part on the work of the Independent JPEG Group.
- **Lucide Icons** — ISC License
- **Cabinet Grotesk Font** — Indian Type Foundry (ITF Free Font License)
- **Onboarding Sample Photos** — See `src/assets/onboarding/CREDITS.md`

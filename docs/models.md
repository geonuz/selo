# Models

Focus, motion blur, exposure and duplicates are judged with classic image
analysis ([rules](../crates/cull-analysis/README.md)). Neural networks add what
it cannot see: faces, eyes, which photos look alike, what you type in the
search field, and an aesthetic score. They all run on the computer with
[ONNX Runtime](https://onnxruntime.ai).

[`models/manifest.json`](../models/manifest.json) is the single source of truth
for each file: URL, size, SHA-256, licence and source. It is compiled into the
app, and a file that does not match is never used.

## Standard: shipped with the app

| Model | File | Size | Licence | What it does |
| --- | --- | --- | --- | --- |
| **YuNet 2023mar** (OpenCV Zoo) | `face_detection_yunet_2023mar.onnx` | 0.2 MB | MIT | Finds faces. The only required model. |
| **MediaPipe Face Mesh V2** (Google; ONNX by PINTO0309) | `face_landmarks_detector_Nx3x256x256.onnx` | 5.0 MB | Apache-2.0 | 478 points a face: eye opening, head pose |
| **MediaPipe Face Blendshapes V2** (Google; ONNX mirrored by fernandotonon) | `face_blendshapes_v2.onnx` | 1.1 MB | Apache-2.0 | Tells a blink from a smile that narrows the eyes |
| **CLIP ViT-B/32** image, int8 (OpenAI; ONNX by Xenova) | `clip-vit-b32-vision-int8.onnx` | 88.6 MB | MIT | Fingerprint of a photo, on the CPU |
| CLIP ViT-B/32 image, fp16 | `clip-vit-b32-vision-fp16.onnx` | 176 MB | MIT | The same on a DirectX 12 GPU |
| **CLIP ViT-B/32** text, fp16 | `clip-vit-b32-text-fp16.onnx` | 127 MB | MIT | Fingerprint of a search |
| **LAION-Aesthetics V1**, linear head | compiled into the app | 2 KB | MIT | Aesthetic score, relative to the event |

`pnpm models` downloads this set without the fp16 image model (222 MB).
`pnpm models --gpu` adds it, as the installer and the portable ZIP do (398 MB).

## Maximum: the optional pack

Chosen in *Settings → Analysis* or in the welcome tour. About 1 GB; every file is
needed.

| Model | File | Size | Licence | What it adds |
| --- | --- | --- | --- | --- |
| **CLIP ViT-L/14** image, int8 (OpenAI; ONNX by Xenova) | `clip-vit-l14-vision-int8.onnx` | 306 MB | MIT | Better search and aesthetic score |
| **CLIP ViT-L/14** text, fp16 | `clip-vit-l14-text-fp16.onnx` | 248 MB | MIT | Search in a project analysed in Maximum |
| **DINOv2 ViT-B/14**, fp32 (Meta; ONNX by onnx-community) | `dinov2-base-fp32.onnx` | 347 MB | Apache-2.0 | Separates near-duplicates from different scenes |
| **RF-DETR-Seg Small** (Roboflow) | `rfdetr-seg-small-384-w16.onnx` | 62 MB | Apache-2.0 | Finds the subject when no face is usable |
| **RetinaFace ResNet-50** (biubug6) | `retinaface-r50-w16.onnx` | 55 MB | MIT | Finds small faces in group photos |
| **LAION-Aesthetics V2**, linear head | compiled into the app | 3 KB | Apache-2.0 | Aesthetic score for ViT-L/14 |

The models used are stored with every analysis (`models_id`): switching
precision measures the photos again, and fingerprints of the two sets are never
compared.

`rfdetr-seg-small-384-w16.onnx` and `retinaface-r50-w16.onnx` are served from
this repository's `models-v1` release. Each app version accepts only the
checksums it was built with: publish changed files under a new `models-v*` tag
and never replace the files of an existing one.

### Download and check

1. The disk must hold what is left to download plus 256 MB.
2. Each file downloads into `<file>.part` and resumes where it stopped. Its
   SHA-256 is checked before it is renamed into place. A wrong file is fetched
   again, 3 times at most.
3. Each model runs once on synthetic input and is compared with reference
   outputs ([`maximum-check.json`](../crates/cull-ml/assets/maximum-check.json)).
   A model that loads but computes wrong on this processor stops here.
4. Until the pack is ready, or if it fails to load, analyses run in Standard.

| Failure code | Meaning |
| --- | --- |
| `cancelled` | Paused; resuming continues from the parts on disk |
| `offline`, `diskFull` | No network; not enough space |
| `checksum` | A file never matched its SHA-256 |
| `checkFailed` | A model computes wrong results on this computer |
| `notFound` | The server has no such file |
| `unsupported` | No file for this processor |

DINOv2 ships in fp32 because its int8 export depends on the processor's integer
kernels: measured on x86, its fingerprints had a cosine of 0.13 to the fp32
ones. fp16 saves download but runs 20 to 30 % slower on an x86 CPU.

### Converted models

RF-DETR-Seg and RetinaFace have no usable upstream ONNX export. Both can be
built from the official weights with Python 3.11 or 3.12:

```powershell
pip install -r scripts/export-models.requirements.txt
python scripts/export-models.py --target retinaface --out-dir models/maximum --update-manifest
python scripts/export-models.py --target rfdetr --out-dir models/maximum --update-manifest
pnpm models:maximum
cargo run --release -p cull-ml --example maximum_check -- models/maximum
```

`--update-manifest` records the new size and SHA-256, `models:maximum` fetches
the other files and the last line checks the whole pack. Another export has
another checksum: publish it under a new `models-v*` tag, change the URLs in the
manifest and rebuild the app. `SELO_MODELS_BASE_URL=<server>` makes the app and
`scripts/fetch-models.mjs` read every model from `<server>/<file name>`.

### Releasing better models

The manifest is compiled into the app, so new models arrive with a new version
of selo. After the app update, a photographer who uses Maximum is told that new
models are available and downloads only the files that changed; the replaced ones
are deleted once the new pack passes its check. Until then analyses run in
Standard.

1. Publish the file in a new pre-release. A model release must never become the
   latest one, which the app reads to find its updates:
   `gh release create models-v2 <files> --prerelease --latest=false`
2. In `models/manifest.json`, set its `url`, `size`, `sha256` and a new `tag`.
   Analyses are stored under the tags: photos measured by the previous model are
   measured again at the next analysis. A test fails if the tag stays the same.
3. Rebuild the reference outputs
   (`cargo run --release -p cull-ml --example maximum_check -- --references <folder>`)
   and check the pack.
4. Release a new version of the app.

New weights of the same network need nothing else. Another network also needs its
input size, preprocessing and output reading changed in
[`maximum.rs`](../crates/cull-ml/src/maximum.rs); another CLIP model has to
replace the image and text models together, since search compares the two. The
Standard models follow the same steps, but ship inside the app.

## `scripts/fetch-models.mjs`

Node 20 or later, no dependencies. Files already there with the right checksum
are skipped.

| Option | Effect |
| --- | --- |
| `--gpu` | Adds the fp16 image model |
| `--maximum` | Downloads the Maximum pack into `models/maximum/` |
| `--all` | Everything in the manifest |
| `--only <id,id>` | Only these models |
| `--check` | Verifies only; exits with 1 on a missing or corrupt file |
| `--strict` | Any failed download is an error |
| `--dir <folder>` | Another folder than `models/` |

## Limits

- A laugh with the eyes squeezed shut reads open; eyes behind sunglasses are
  guessed.
- Faces smaller than about 1 % of the long side are not reliably found in
  Standard.
- Animal faces are sometimes taken for faces.
- The text models understand English. [`query.rs`](../crates/cull-engine/src/query.rs)
  translates known Korean, French, Spanish, German and Italian words; others
  pass through.

## Licences and training data

Every weight is MIT or Apache-2.0
([THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)). The training data have
their own terms: YuNet and RetinaFace were trained on WIDER FACE (research
use), CLIP on OpenAI's image-text set, the LAION heads on public ratings, Face
Mesh and Blendshapes on Google's data, DINOv2 on LVD-142M, RF-DETR-Seg on COCO.
No dataset is distributed with selo. Why each model was chosen, and which were
rejected, is in [`crates/cull-ml/README.md`](../crates/cull-ml/README.md#models).

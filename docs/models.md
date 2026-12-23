# Models

Focus, motion blur, exposure and duplicates are judged with classic image
analysis ([rules](../crates/cull-analysis/README.md)). Neural networks add what
it cannot see: faces, eyes, which photos look alike, what you type in the
search field, and an aesthetic score. They all run on the computer with
[ONNX Runtime](https://onnxruntime.ai).

[`models/manifest.json`](../models/manifest.json) is the single source of truth
for each file: URL, size, SHA-256, licence and source. It is compiled into the
app, and a file that does not match is never used.

The app downloads all of them once, at its first launch: 854 MB. Standard and
Maximum differ only in speed and precision; nothing more is downloaded to switch.

## Used in both precisions

| Model | File | Size | Licence | What it does |
| --- | --- | --- | --- | --- |
| **YuNet 2023mar** (OpenCV Zoo) | `face_detection_yunet_2023mar.onnx` | 0.2 MB | MIT | Finds faces. The only required model. |
| **MediaPipe Face Mesh V2** (Google; ONNX by PINTO0309) | `face_landmarks_detector_Nx3x256x256.onnx` | 5.0 MB | Apache-2.0 | 478 points a face: eye opening, head pose |
| **MediaPipe Face Blendshapes V2** (Google; ONNX mirrored by fernandotonon) | `face_blendshapes_v2.onnx` | 1.1 MB | Apache-2.0 | Tells a blink from a smile that narrows the eyes |
| **SigLIP 2 ViT-B/16-224** image, fp16 (Google; ONNX by onnx-community) | `siglip2-b16-vision-fp16.onnx` | 186 MB | Apache-2.0 | Fingerprint of a photo: search, aesthetic score, similar shots |
| **SigLIP 2 ViT-B/16-224** text, fp16 with an int8 word table | `siglip2-b16-text-fp16-i8.onnx` | 369 MB | Apache-2.0 | Fingerprint of a search, in Korean, English and other languages |
| SigLIP 2 tokenizer | `siglip2-tokenizer.model` | 4.2 MB | Apache-2.0 | Splits the search into tokens |
| **Aesthetic score**, taught by LAION-Aesthetics V2 | compiled into the app | 9 KB | Apache-2.0 | Aesthetic score, relative to the event |

## Used in Maximum only

Chosen in *Settings → AI analysis* or in the welcome tour.

| Model | File | Size | Licence | What it adds |
| --- | --- | --- | --- | --- |
| **DINOv2 ViT-B/14** (Meta; ONNX by onnx-community) | `dinov2-base-fp16.onnx` | 172 MB | Apache-2.0 | Separates near-duplicates from different scenes |
| **RF-DETR-Seg Small** (Roboflow) | `rfdetr-seg-small-384-fp16.onnx` | 62 MB | Apache-2.0 | Finds the subject when no face is usable |
| **RetinaFace ResNet-50** (biubug6) | `retinaface-r50-fp16.onnx` | 55 MB | MIT | Finds small faces in group photos |

The models used are stored with every analysis (`models_id`): switching
precision measures the photos again, and fingerprints of the two sets are never
compared.

Every file is served from this repository's `models-v1` release. Each app
version accepts only the checksums it was built with: publish changed files under a new `models-v*` tag
and never replace the files of an existing one.

### Download and check

1. The disk must hold what is left to download plus 256 MB.
2. Each file downloads into `<file>.part` and resumes where it stopped. Its
   SHA-256 is checked before it is renamed into place. A wrong file is fetched
   again, 3 times at most.
3. Each model of Maximum runs once on synthetic input and is compared with reference
   outputs ([`maximum-check.json`](../crates/cull-ml/assets/maximum-check.json)).
   A model that loads but computes wrong on this processor stops here.
4. No analysis starts before every file is there. If a Maximum model fails its
   check, analyses run in Standard.

The download starts by itself when a file is missing: at the first launch, after
an update that changes a model, or after a pause.

To install selo on a computer without internet, copy the `models` folder of
another one into its data folder ([where](architecture.md#where-data-lives)).

| Failure code | Meaning |
| --- | --- |
| `cancelled` | Paused; resuming continues from the parts on disk |
| `offline`, `diskFull` | No network; not enough space |
| `checksum` | A file never matched its SHA-256 |
| `checkFailed` | A model computes wrong results on this computer |
| `notFound` | The server has no such file |
| `unsupported` | No file for this processor |

The three models of Maximum compute in fp16, which is what makes them fast on a
GPU. Compared with fp32 on 40 public photos: the same faces and subjects, and
fingerprints with a cosine of at least 0.9999. DINOv2 in int8 depends on the processor's integer kernels: measured
on x86, its fingerprints had a cosine of 0.13 to the original ones.

### Converted models

RF-DETR-Seg and RetinaFace have no usable upstream ONNX export; the SigLIP 2 text
model and DINOv2 are made smaller. All can be built again with Python 3.11 or
3.12:

```powershell
pip install -r scripts/export-models.requirements.txt
python scripts/export-models.py --target retinaface --out-dir models --update-manifest
python scripts/export-models.py --target rfdetr --out-dir models --update-manifest
python scripts/export-models.py --target dinov2 --out-dir models --update-manifest
python scripts/export-models.py --target siglip2 --out-dir models --update-manifest
pnpm models
cargo run --release -p cull-ml --example maximum_check -- models
```

`--update-manifest` records the new size and SHA-256, `pnpm models` fetches
the other files and the last line checks the models of Maximum. Another export has
another checksum: publish it under a new `models-v*` tag, change the URLs in the
manifest and rebuild the app. `SELO_MODELS_BASE_URL=<server>` makes the app and
`scripts/fetch-models.mjs` read every model from `<server>/<file name>`.

### Releasing better models

The manifest is compiled into the app, so new models arrive with a new version
of selo. After the app update, only the files that changed are downloaded, and
the replaced ones are deleted once the new ones pass their check.

1. Publish the file in a new pre-release. A model release must never become the
   latest one, which the app reads to find its updates:
   `gh release create models-v2 <files> --prerelease --latest=false`
2. In `models/manifest.json`, set its `url`, `size`, `sha256` and a new `tag`.
   Analyses are stored under the tags: photos measured by the previous model are
   measured again at the next analysis. A test fails if the tag stays the same.
3. Rebuild the reference outputs
   (`cargo run --release -p cull-ml --example maximum_check -- --references <folder>`)
   and check the models.
4. Release a new version of the app.

New weights of the same network need nothing else. Another network also needs its
input size, preprocessing and output reading changed in
[`maximum.rs`](../crates/cull-ml/src/maximum.rs); another search model
replaces the image model, the text model, the tokenizer and the constants of
[`siglip-constants.py`](../scripts/siglip-constants.py) together.

## `scripts/fetch-models.mjs`

Node 20 or later, no dependencies. Files already there with the right checksum
are skipped.

| Option | Effect |
| --- | --- |
| `--only <id,id>` | Only these models |
| `--check` | Verifies only; exits with 1 on a missing or corrupt file |
| `--dir <folder>` | Another folder than `models/` |

## Limits

- A laugh with the eyes squeezed shut reads open; eyes behind sunglasses are
  guessed.
- Faces smaller than about 1 % of the long side are not reliably found in
  Standard.
- Animal faces are sometimes taken for faces.
- The search model reads Korean but not every event word: [`query.rs`](../crates/cull-engine/src/query.rs)
  replaces those by their English.

## Licences and training data

Every weight is MIT or Apache-2.0
([THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)). The training data have
their own terms: YuNet and RetinaFace were trained on WIDER FACE (research
use), SigLIP 2 on Google's WebLI, the LAION predictor on public ratings, Face
Mesh and Blendshapes on Google's data, DINOv2 on LVD-142M, RF-DETR-Seg on COCO.
No dataset is distributed with selo. Why each model was chosen, and which were
rejected, is in [`crates/cull-ml/README.md`](../crates/cull-ml/README.md#models).

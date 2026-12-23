# cull-ml

Neural networks of selo: faces, eye state, SigLIP 2 embeddings (similar
shots, text search) and aesthetic score, run locally with ONNX Runtime
through the [`ort`](https://crates.io/crates/ort) crate, on the CPU or a
GPU (DirectML).

```rust
let models = ModelSet::load(&models_dir, &RuntimeOptions::default())?; // verifies SHA-256
models.prepare(workers);                 // sessions created now, kept
let obs = models.analyze(&rgb_image)?;   // faces + mesh + blendshapes, embedding, aesthetic
let obs = models.analyze_with_detail(&preview, &|long_edge| full_size(long_edge))?; // small faces
let q = models.embed_text("꽃을 든 신부")?;  // dot product with obs.search_embedding
models.accelerator();                    // "CPU" | "DirectML"

// Maximum precision (see below)
let max = MaximumModels::load(&models_dir, &opts)?;      // verifies, one session per model
max.check(&|progress| ())?;                             // reference outputs, before first use
let obs = models.analyze_maximum(&max, &preview, &detail)?;
```

`ModelSet` is `Send + Sync`; `analyze` may be called from many threads at
once. `ort` 2.0's `Session::run` takes `&mut self`, so each model has a
small pool of sessions, up to the number of CPU cores (2 on a GPU), kept for the life of the `ModelSet`. `prepare(workers)` creates
them in advance, in parallel (0.1 s per worker and model on an M4); without
it they are created on first use.

## Models

All weights and code are licensed for commercial closed-source
distribution. Licenses were checked on the primary source (links below); the
compiled-in `models/manifest.json` records URL, size, SHA-256, license and
purpose of every file. Model files are **not** in git: run
`node scripts/fetch-models.mjs` (Node ≥ 20, no dependencies; `--check`
verifies only).

| Model | File (size) | License | Used for |
|---|---|---|---|
| **YuNet 2023mar** (OpenCV Zoo, Shiqi Yu et al.) | `face_detection_yunet_2023mar.onnx` (0.23 MB) | MIT — [LICENSE](https://github.com/opencv/opencv_zoo/blob/main/models/face_detection_yunet/LICENSE) | faces: box, score, 5 landmarks. **Required.** |
| **MediaPipe Face Mesh V2** (Google), ONNX by [PINTO_model_zoo #410](https://github.com/PINTO0309/PINTO_model_zoo/tree/main/410_FaceMeshV2) | `face_landmarks_detector_Nx3x256x256.onnx` (5.0 MB) | Apache-2.0 — [model card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Face%20Mesh%20V2.pdf) ("Licensed under Apache License, Version 2.0"); PINTO folder LICENSE: Apache-2.0 | eye open/closed, head pose |
| **MediaPipe Face Blendshapes V2** (Google), ONNX mirrored by [fernandotonon](https://huggingface.co/fernandotonon/QtMeshEditor-models), checked against MediaPipe's TFLite reference vectors | `face_blendshapes_v2.onnx` (1.1 MB) | Apache-2.0 — [model card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20Blendshape%20V2.pdf) | blink / squint / smile → eye state (optional: the EAR alone without it) |
| **SigLIP 2 ViT-B/16-224 image tower**, fp16 (Google; ONNX by [onnx-community](https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX)) | `siglip2-b16-vision-fp16.onnx` (186 MB) | Apache-2.0 — [model card](https://huggingface.co/google/siglip2-base-patch16-224) | search, aesthetic score, Standard grouping |
| **SigLIP 2 ViT-B/16-224 text tower**, fp16 with its word table in int8 (`scripts/export-models.py`) | `siglip2-b16-text-fp16-i8.onnx` (369 MB) | Apache-2.0 | text search |
| **SigLIP 2 tokenizer** (SentencePiece, 256,000 Gemma pieces) | `siglip2-tokenizer.model` (4.2 MB) | Apache-2.0 | text search |
| **Constants**: mean image and prompt embeddings, aesthetic head (`scripts/siglip-constants.py`) | `assets/siglip2_b16.f32` (9 KB, compiled in) | taught by LAION-Aesthetics V2, Apache-2.0, copy in `assets/` | grouping, search, aesthetic score |
| ONNX Runtime 1.31 (Microsoft) via `ort` 2.0.0-rc.15 | statically linked | MIT / `ort`: MIT OR Apache-2.0 | runtime |

The app downloads them, with the three of Maximum (see below), at its first
launch: 854 MB.

**Provenance caveat for legal review** (licenses of the *weights* are
permissive; the training data have their own terms, as for virtually every
public model): YuNet was trained on WIDER FACE (research-use dataset terms),
SigLIP 2 on Google's private WebLI set, the LAION predictor behind the
aesthetic head on SAC/LAION-Logos/AVA ratings, Face Mesh on Google's own data. No
model here is distributed under a non-commercial license.

Rejected after evaluation:
- **OpenVINO `open-closed-eye-0001`** (Apache-2.0, 46 KB, 32x32 eye-crop
  classifier; ONNX at `storage.openvinotoolkit.org/.../open_closed_eye.onnx`):
  trained on MRL Eye (near-infrared driver-monitoring crops); on our colour
  photos it caught only 17/26 closed eyes vs 24/24 for the mesh EAR.
- **CLIP ViT-B/32 and ViT-L/14** (MIT), used by Pelli Instant: English only, and
  behind SigLIP 2 in every role (next section).
- **SigLIP 2 int8 exports**: far from fp32 (search loses most of its quality).
  The word table alone in int8, one scale per row: cosine ≥ 0.999, 565 → 369 MB;
  in 4 bits, Korean search drops from 61.8 to 53.7 %.
- **SigLIP 2 B/32-256**: as large, a little worse everywhere.
- **DINOv3**: its own licence, with conditions. **aesthetic-predictor-v2.5**: AGPL.
- InsightFace (buffalo, non-commercial) and any NC/GPL weights: excluded.

## Why these models

Measured in December 2026 on public photos, none of them in the repository.

| Role | Before | Now | Measured on |
|---|---|---|---|
| Korean search, right photo first among 1,000 | 11 % (B/32 and L/14, through a dictionary) | **69 %** | Crossmodal-3600 captions |
| English search, same test | 55 % (B/32), 56 % (L/14) | **72 %** | Crossmodal-3600 captions |
| Korean event words, right photo first | 17 of 20 | **19 of 20** | 39 Flickr CC event photos |
| Aesthetic score, rank correlation with people | 0.13 (V1 on B/32), 0.38 (V2 on L/14) | **0.43** | 1,000 AADB photos |
| Same moment or not, Standard (AUC) | 0.934 (B/32) | **0.965** | 464 Commons event photos with their times |
| Same moment or not, Maximum (AUC) | 0.980 (DINOv2) | 0.980, kept | the same |
| Eyes closed | mesh + blendshapes | kept; OCEC-L calls 483 of 1,290 faces closed, on most of the 40 checked by eye wrongly | faces of the 503 event photos |
| Faces found, large / small | 0.91 / 0.86 (YuNet), 0.94 / 0.87 with RetinaFace | kept | WIDER FACE event photos |

One SigLIP 2 embedding thus replaces two CLIP models; DINOv2 stays for Maximum
grouping only. RetinaFace alone finds fewer small faces than YuNet: the two stay
together.

## Pipeline and preprocessing

`analyze(img)` on an upright RGB photo of any size:

1. **Working copy**: long side ≤ 1280 (box filter, `fast_image_resize`).
2. **Faces (YuNet)**. The published ONNX declares a fixed 1x3x640x640 input
   but the graph is fully convolutional: at load we rewrite the declared
   input H/W (and output anchor dims) as symbolic in the protobuf (weights
   untouched, checksum verified on the original), so it runs at the photo's
   aspect ratio. Input BGR float 0–255 NCHW, zero-padded to multiples of 32.
   Decoding per stride 8/16/32: `score = sqrt(clamp(cls)·clamp(obj))`,
   `cx = (col+dx)·s`, `w = exp(dw)·s`, landmarks `(col+kx)·s`; score ≥ 0.6;
   NMS IoU 0.3. Passes: 640 px long side; + 1280 px when a face is < 40 px
   (at 640) or ≥ 3 faces (groups); 320 px when nothing was found (face filling
   a close-up; YuNet is trained for ~10–300 px faces). Coordinates are mapped
   back to normalised upright coordinates; faces sorted largest first.
3. **Detail image** (`analyze_with_detail`): when a face confident enough
   to be a subject (≥ 0.8) has 12-40 px between the eyes at 1440 px, or
   3 faces have under 64 px (a group), the caller is asked once for the
   same photo at a larger size (enough for 64 px between the eyes, at most
   2.5x: the RAW's full-size JPEG or the camera JPEG at 1/2 scale); the
   mesh then reads every face on it.
4. **Face mesh** (24 largest faces whose box is ≥ 48 px in the sampled
   image, i.e. ≥ 20 px between the eyes for a frontal face,
   `eyes::MIN_IOD_PX`; profiles included): square crop of 1.3 x
   max(face w, h) centred on the box, rotated so the eye line is
   horizontal, sampled from the most detailed image (pre-reduced with the
   SIMD resizer, then bilinear) to 256x256 RGB [0,1], batched by 8. Face
   Mesh returns 478 landmarks + face presence (`mesh_presence`: < 0.5 = not
   a face, e.g. a bicycle part YuNet boxed). **Tilted heads**: when the
   mesh's own eye line (corners 33 → 263) differs from the crop's by more
   than 8°, the face is read again on MediaPipe's tracking crop (rotated
   along that line, centred on the landmarks, 1.5 x their extent), at most
   3 passes: YuNet reads a head tilted by 52° as −2°, and the mesh then
   put the eyes on the eyebrows (EAR "open" for closed eyes). On the
   calibration shoots a re-crop happened for 129 of 522 face readings
   (portrait session 46/160, spa shoot 70/268, Mariage-Test 13/94), with no
   change to the labelled eye states. Eye aspect
   ratio `EAR = (|p2-p6|+|p3-p5|) / 2|p1-p4|` (indices 33/160/158/133/153/144
   and 362/385/387/263/373/380), `p_open = sigmoid((EAR - 0.145) / 0.012)`.
   `None` when presence < 0.5 or the eye is hidden (narrower than 0.45x the
   other eye). Head pose (`pose`): yaw from the depth across the cheeks
   (234 → 454), pitch from forehead → chin (10 → 152), roll from the eye
   corners plus the crop rotation, mouth opening = inner lips (13-14) /
   inner mouth width (78-308).
5. **Blendshapes** (every face the mesh read, CPU, ~1 ms): x, y of the 146
   landmarks of MediaPipe's `kLandmarksSubsetIdxs`, in crop pixels → 52
   ARKit scores; kept in `expression` (blink, squint per eye, smile, jaw).
   The eye state then combines both readings, per eye:
   `p_open = sigmoid(0.5·clamp((EAR − 0.145)/0.012, ±5) + (0.70 − b)/0.05)`
   with `b = blink − 0.35·squint·smile + 0.2·squint·(1 − smile)`. The EAR is
   decisive for eyes shut tight, relaxed or squeezed (0.00-0.05; the
   blendshapes still give blink 0.4-0.55 with a high squint there); the
   blendshapes tell a smile (blink 0.3-0.5, squint × smile high, EAR
   0.15-0.19) from a blink (0.65-0.85). Calibrated on 26 hand-labelled faces
   of three real shoots and checked on 220 faces both readings call open
   (all ≥ 0.99): open smiles and downcast looks ≥ 0.75, blinks and closed
   poses ≤ 0.33 except two squeezed laughs (read open, which the culling
   treats as intended). `models_id` tag `blendshapes-v2-eye1`.
6. **SigLIP 2 image**: the whole image squashed to 224x224 (Catmull-Rom, PIL
   bicubic), `/127.5 − 1`, NCHW → `pooler_output` (768), L2-normalised:
   `search_embedding`. In Standard, `embedding` is the same minus the mean
   embedding of 3,600 photos, normalised again: cosines then spread like DINOv2's
   (medians 0.91 within a moment and 0.65 otherwise), so both share thresholds.
7. **Aesthetic**: `w · e + b` on the search embedding, on the scale of LAION V1.
8. **Text**: lower-case, whitespace collapsed to `▁`, BPE with byte fallback,
   `tokens[..63] + [1]`, zero-padded to 64, int64 → `pooler_output`,
   L2-normalised, minus the mean of ten generic prompts. Without that step, some
   photos come up for every search (Korean: 63 instead of 69 %).

`models_id` (stored with each analysis):
`yunet-2023mar+facemesh-v2-ear3+blendshapes-v2-eye1+siglip2-b16-fp16-sq1`
(`ear3`, `eye1` and `sq1` are the mesh, blendshapes and SigLIP preprocessing
revisions: a change re-analyses the photos). `ModelSet::searches` tells whether
photos were measured by the search model in use.

## Maximum precision

`MaximumModels` (module `maximum`) loads the three files of the `maximum`
bundle (289 MB; an entry with an `arch` in the manifest is for that
architecture only, none today); `analyze_maximum` then adds, to the
same faces, mesh, blendshapes, search and aesthetic score:

| Step | Standard | Maximum |
|---|---|---|
| faces | YuNet | YuNet, plus **RetinaFace R50** at 1280 px on group photos (YuNet found 3+ faces or a face under 1/16 of the long side; score ≥ 0.9, a new face only where YuNet has none): its faces get the mesh and blendshapes too |
| grouping embedding (`embedding`) | SigLIP 2 minus its mean | **DINOv2 B/14**, CLS of the photo squashed to 224x224, ImageNet normalisation (its int8 export is right or garbage depending on the processor's integer kernels) |
| subject without a usable face | — | **RF-DETR-Seg Small** (384x384 squashed, ImageNet normalisation): largest person (COCO 1) or animal (16-25) mask scoring ≥ 0.5 and covering ≥ 1% of the frame → `subject` |

`models_id` = the Standard one + `dinov2-b14-fp16-sq`,
`rfdetr-seg-s-384-fp16`, `retinaface-r50-fp16`
(`is_maximum_models_id`): switching precision re-analyses the photos.

They run on the GPU like the other models, in fp16. On the CPU each keeps 2
sessions (DINOv2 with 2 threads each, ~400 MB a session) and the engine runs at
most `MaximumModels::max_workers()` workers (8, or 4 below 12 GB or 8 cores):
more only wait, holding decoded photos in memory. `MaximumModels::check` runs each
model on a synthetic input and compares its outputs with references computed from
its fp32 export (`assets/maximum-check.json`, the same for every processor;
Pearson ≥ 0.99, RF-DETR as the mean per class because fp16 reorders its
queries): the app does it once after the download ("preparing"); a failure is
`MlError::Pack` naming the model. `examples/maximum_check.rs` runs it by hand,
recomputes the references (`--references`), and tries another variant of a model
(`--file dinov2 dinov2-base-int8.onnx`: rejected on x86, correlation 0.49).

Milliseconds on an integrated Radeon 780M: DINOv2 16, RF-DETR 46 (photos without a
usable face only), RetinaFace 63 (group photos only).

## Accuracy observed

On 70+ freely licensed photos (Wikimedia Commons, Openverse/Flickr CC; kept
locally in `samples/`, never committed): portraits, couples, families,
group/crowd shots, closed eyes (singers, sleeping, laughing), profiles,
animals, landscapes. Most are ≤ 2 MP Flickr renditions, i.e. *harder* than
real 24 MP files for small faces.

- **Faces**: every frontal/three-quarter face of the portraits, couples and
  families found (conf 0.83–0.96); crowd shots at 1024 px: 50–276 faces of
  6–15 px found (not exhaustively counted); close-ups filling the frame and
  two human profiles found (eyes `None` for profiles). Misses: ~25 px faces
  of three low-contrast vintage full-length bride scans (also missed at
  full resolution). False positives: 2 tiny boxes on a patterned fabric
  (fine pass), animal faces (lion, lynx) at 0.63–0.81. 0 faces on 7
  landscapes / seascapes, flower close-ups and back-view or silhouette
  couples.
- **Eyes**, on three real shoots judged by the photographer (a 165-photo
  D810 portrait session, a 144-photo delivered spa shoot, the Mariage-Test
  set), EAR + blendshapes against the EAR alone: on Strict, the portrait
  session flags 8 photos instead of 18, all with closed eyes (both real
  blinks kept; dropped: smiles, downcast looks, a laugh read as closed); on
  Balanced, the spa shoot's group photos lose their 2 false "eyes closed"
  (downcast looks during a laugh) and keep one boy with his eyes really
  shut; no new flag anywhere. Eye probabilities of faces both readings call
  open stay ≥ 0.99 (220 faces). Unknown (`None`) for a face lying at 90°
  and faces < 20 px IOD. Known failures: eyes behind sunglasses (guessed
  by the mesh), very small or low-quality faces.
- **On 503 public event photos** (464 from Wikimedia Commons with their capture
  times, 39 from Flickr), through the engine: 76 % of the shots taken within 3 s
  share a group in Standard, 80 % in Maximum. "모자 던지기", "들러리" and
  "흑백사진" bring up hats in the air, bridesmaids and black and white photos.
- **Search scores** are low and only relative: keep what is within 0.05 of the
  best one.

## Performance

Measured on the dev container: Intel Xeon 2.1 GHz (AVX-512 VNNI, SHA-NI),
4 vCPUs **shared with other builds** (load average 4–9 during the runs), so
wall times are pessimistic; CPU time per photo (`/proc/thread-self/schedstat`)
is the more stable number. Release build, `intra_threads = 1`.

| Stage (24 MP photo) | CPU ms |
|---|---|
| resize to 1280 (box) | ~16 |
| YuNet 640 pass / 1280 pass / 320 pass | ~6 / ~25 / ~2 |
| Face Mesh, per face (crop + inference) | ~15 |

- Whole analysis of 24 MP photos by the engine, Ryzen 7 H 255 (8 cores) with its
  integrated Radeon 780M, 8 workers: 26 photos/s in Standard and 10 in Maximum with
  DirectML, 5.7 and 1.4 on the CPU. One worker per physical core: 16 on these 8
  cores were half as fast.
  `examples/validate bench THREADS ROUNDS IMG…` prints wall and CPU time.
- The first search loads the text model; the next ones take ~0.2 s.

## Execution providers

The Cargo feature `directml` (release builds) adds the DirectML provider for
the SigLIP 2 image tower, Face Mesh and the three models of Maximum.
`Acceleration::Auto` tries it and falls back to the CPU with the same file and a
log line, also when the GPU fails during an analysis; `accelerator()` tells what
is in use. YuNet always runs on the CPU (6 ms, and DirectML refuses photos of
several shapes), as do the blendshapes and the text tower. Face Mesh gets one face
at a time: a new batch size makes DirectML compile the model again. Graph
optimisation level 3, telemetry disabled, intra-op spinning off when
`intra_threads > 1`.

Models with symbolic input sizes get them fixed at session creation
(`with_dimension_override`: DINOv2 `1x3x224x224`), so ONNX Runtime folds the shape arithmetic.

## Packaging ONNX Runtime

`ort` (`download-binaries`) fetches pyke's prebuilt static ONNX Runtime 1.31
from `cdn.pyke.io` at build time (cached, checksum verified, honours
`HTTPS_PROXY`). On Windows x64 that build always links DirectML, so
`DirectML.dll` must sit next to the `.exe`: `release.yml` takes the one
`copy-dylibs` leaves in `target/<profile>/`, not the older one in System32.
`ORT_LIB_PATH` with `ORT_PREFER_DYNAMIC_LINK=1` links another build instead.

The models are not packaged: the engine downloads them into the data folder of
the app (`cull-engine/src/modelpack.rs`).

## Tests and tools

- `cargo test -p cull-ml`: unit tests (protobuf patch, NMS, sampling,
  tokenizer against reference ids, constants, manifest,
  checksum errors) and integration tests (`tests/models.rs`): degenerate
  images (0x0, 1x1, 3x2000, noise), concurrency = sequential results,
  missing/corrupt models, faces-only degradation, and on real photos
  (portraits open, closed eyes, landscapes without faces, burst vs unrelated
  similarity, text search ranking). Tests needing models or samples print
  `SKIP` and pass when those are absent (`PELLI_CULL_MODELS`,
  `PELLI_CULL_SAMPLES` override the folders).
- `cargo run --release -p cull-ml --example validate -- MODE …` with modes
  `faces`, `json`, `emb`, `similar`, `search "query"`, `bench THREADS
  ROUNDS`, `scale IOD,…` (eye state vs face size), `resize`.

## Known limitations

- Eye state: a laugh with the eyes squeezed shut reads open (by design: it
  is an expression, not a blink); eyes behind sunglasses are guessed by the
  mesh (one false "closed" on Strict in the calibration shoots); very small
  or low-quality faces may still read closed. Without the blendshapes file
  the EAR alone decides, and smiles narrowing the eyes read closed more
  often. The culling only flags closed eyes on group photos (and portraits
  on Strict).
- Faces below ~1 % of the photo's long side (crowds) are not reliably found
  (and never get an eye state); small low-contrast faces (vintage scans,
  veils) can be missed.
- Animal faces are sometimes detected as faces (no eye state for them).
- The search model misses some Korean event words ("하객", "들러리");
  `cull-engine/src/query.rs` replaces them by their English.

#!/usr/bin/env python3
"""
Make crates/cull-ml/assets/siglip2_b16.f32: the mean image embedding, the mean
embedding of generic prompts and the aesthetic head of SigLIP 2 B/16-224.

  python scripts/siglip-constants.py PHOTOS MODELS

PHOTOS: the 3,600 JPEGs of Crossmodal-3600 (https://google.github.io/crossmodal-3600/).
MODELS: siglip2-b16-vision-fp16.onnx, siglip2-b16-text-fp16-i8.onnx (models/manifest.json);
  tokenizer.json of google/siglip2-base-patch32-256; vision_model_int8.onnx of
  Xenova/clip-vit-large-patch14; sac+logos+ava1-l14-linearMSE.f32, the LAION V2 predictor
  (christophschuhmann/improved-aesthetic-predictor @ 6934dd81, no activations) with its
  layers multiplied into 768 weights and a bias.
Needs numpy, onnxruntime, pillow and tokenizers.
"""

import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import onnxruntime as ort
from PIL import Image
from tokenizers import Tokenizer

ROOT = Path(__file__).resolve().parent.parent
PROMPTS = ["사진", "사람", "물건", "풍경", "a photo", "an object", "a person", "a place", "an animal", "text"]
RIDGE = 3.0
# The score keeps the scale of the LAION V1 predictor: median and MAD on event photos.
# The raw head reads 4.886 and 0.109 on the 464 event photos used to choose the models.
RAW, WANTED = (4.886, 0.109), (4.33, 0.39)
CLIP_MEAN = np.array([0.48145466, 0.4578275, 0.40821073], np.float32)
CLIP_STD = np.array([0.26862954, 0.26130258, 0.27577711], np.float32)


def session(path: Path) -> ort.InferenceSession:
    options = ort.SessionOptions()
    options.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_BASIC
    return ort.InferenceSession(str(path), options, providers=["CPUExecutionProvider"])


def unit(x: np.ndarray) -> np.ndarray:
    return x / np.linalg.norm(x, axis=-1, keepdims=True)


def squashed(path: Path) -> np.ndarray:
    pixels = np.asarray(Image.open(path).convert("RGB").resize((224, 224), Image.BICUBIC), np.float32)
    return (pixels / 127.5 - 1).transpose(2, 0, 1)


def letterboxed(path: Path) -> np.ndarray:
    image = Image.open(path).convert("RGB")
    w, h = (max(1, round(side * 224 / max(image.size))) for side in image.size)
    canvas = np.ones((224, 224, 3), np.float32) * CLIP_MEAN
    x, y = (224 - w) // 2, (224 - h) // 2
    canvas[y : y + h, x : x + w] = np.asarray(image.resize((w, h), Image.BICUBIC), np.float32) / 255
    return ((canvas - CLIP_MEAN) / CLIP_STD).transpose(2, 0, 1)


def embed(model: ort.InferenceSession, output: str, photos: list[Path], prepare) -> np.ndarray:
    out = []
    with ThreadPoolExecutor() as pool:
        for i in range(0, len(photos), 16):
            batch = np.stack(list(pool.map(prepare, photos[i : i + 16])))
            out.append(unit(model.run([output], {"pixel_values": batch})[0].astype(np.float32)))
    return np.concatenate(out)


def main() -> None:
    photos, models = sorted(Path(sys.argv[1]).glob("*.jpg")), Path(sys.argv[2])
    images = embed(session(models / "siglip2-b16-vision-fp16.onnx"), "pooler_output", photos, squashed)
    teacher = embed(session(models / "vision_model_int8.onnx"), "image_embeds", photos, letterboxed)
    v2 = np.fromfile(models / "sac+logos+ava1-l14-linearMSE.f32", "<f4")
    target = teacher @ v2[:-1] + v2[-1]

    mean = images.mean(axis=0)
    centred = images - mean
    weights = np.linalg.solve(centred.T @ centred + RIDGE * np.eye(len(mean)), centred.T @ (target - target.mean()))
    bias = target.mean() - mean @ weights
    scale = WANTED[1] / RAW[1]
    weights, bias = weights * scale, WANTED[0] + (bias - RAW[0]) * scale

    tokenizer = Tokenizer.from_file(str(models / "tokenizer.json"))
    ids = np.array([tokenizer.encode(p.lower()).ids for p in PROMPTS], np.int64)
    text = session(models / "siglip2-b16-text-fp16-i8.onnx")
    prompts = unit(text.run(["pooler_output"], {"input_ids": ids})[0].astype(np.float32)).mean(axis=0)

    dest = ROOT / "crates" / "cull-ml" / "assets" / "siglip2_b16.f32"
    np.concatenate([mean, prompts, weights, [bias]]).astype("<f4").tofile(dest)
    print(f"{len(photos)} photos -> {dest}")


if __name__ == "__main__":
    main()

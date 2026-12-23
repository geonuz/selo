#!/usr/bin/env python3
"""
Reproducible ONNX export script for selo's open-source converted models.

Every upstream model is MIT or Apache-2.0 licensed. Rather than depending on
third-party private buckets, selo maintainers and contributors can reproduce
every converted ONNX model directly from upstream weights:

  1. face_blendshapes_v2.onnx        (Google MediaPipe, Apache-2.0)
  2. retinaface-r50-w16.onnx         (biubug6/Pytorch_Retinaface via facexlib, MIT)
  3. rfdetr-seg-small-384-w16.onnx   (Roboflow RF-DETR-Seg Small, Apache-2.0)
  4. siglip2-b16-text-fp16-i8.onnx   (Google SigLIP 2 B/16-224 text, Apache-2.0)
  5. dinov2-base-w16.onnx            (Meta DINOv2 ViT-B/14, Apache-2.0)

Usage:
  pip install -r scripts/export-models.requirements.txt
  python scripts/export-models.py --target all --out-dir models --update-manifest
  python scripts/export-models.py --target blendshapes --out-dir models
  python scripts/export-models.py --target retinaface --out-dir models/maximum
  python scripts/export-models.py --target rfdetr --out-dir models/maximum
  python scripts/export-models.py --target siglip2 --out-dir models
  python scripts/export-models.py --target dinov2 --out-dir models/maximum

After exporting, verify correlation against reference outputs with:
  cargo test -p cull-ml --test models
  cargo run -p cull-ml --example maximum_check -- models/maximum
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST_PATH = ROOT / "models" / "manifest.json"

MEDIAPIPE_TASK_URL = (
    "https://storage.googleapis.com/mediapipe-models/face_landmarker/"
    "face_landmarker/float16/1/face_landmarker.task"
)
RETINAFACE_WEIGHTS_URL = (
    "https://github.com/xinntao/facexlib/releases/download/v0.1.0/"
    "detection_Resnet50_Final.pth"
)
RETINAFACE_REPO_URL = "https://github.com/biubug6/Pytorch_Retinaface.git"
RETINAFACE_COMMIT = "b984b4b775b2c4dced95c1eadd195a5c7d32a60b"
SIGLIP2_TEXT_URL = (
    "https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX/resolve/"
    "dedd1e35000301332db9d8d769b3c0f9d5af72ad/onnx/text_model_fp16.onnx"
)
DINOV2_URL = (
    "https://huggingface.co/onnx-community/dinov2-base-ONNX/resolve/"
    "9a1732c724ef0847dcedf00d3d5a93f61dea0370/onnx/model.onnx"
)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def download(url: str, dest: Path) -> Path:
    if dest.exists() and dest.stat().st_size > 0:
        print(f"  [cache] {dest.name}")
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    part = dest.with_suffix(dest.suffix + ".part")
    print(f"  [download] {url}")
    req = urllib.request.Request(url, headers={"User-Agent": "selo-model-exporter/1.0"})
    with urllib.request.urlopen(req, timeout=120) as resp, part.open("wb") as out:
        shutil.copyfileobj(resp, out)
    part.replace(dest)
    return dest


def pack_weights_fp16(onnx_path: Path, out_path: Path, min_elements: int = 1024) -> None:
    """
    Store large fp32 initializers as fp16 and insert Cast(FLOAT16 -> FLOAT) nodes
    so weights take ~50% disk space while keeping full fp32 compute precision.
    """
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    model = onnx.load(str(onnx_path))
    graph = model.graph
    new_inits = []
    cast_nodes = []
    converted = 0

    for init in graph.initializer:
        if init.data_type == TensorProto.FLOAT:
            arr = numpy_helper.to_array(init)
            if arr.size >= min_elements and np.all(np.isfinite(arr)):
                max_abs = float(np.max(np.abs(arr))) if arr.size else 0.0
                if max_abs < 65000.0:
                    fp16_name = f"{init.name}__fp16"
                    fp16_arr = arr.astype(np.float16)
                    new_inits.append(numpy_helper.from_array(fp16_arr, name=fp16_name))
                    cast_nodes.append(
                        helper.make_node(
                            "Cast",
                            inputs=[fp16_name],
                            outputs=[init.name],
                            to=TensorProto.FLOAT,
                            name=f"Cast_{init.name}",
                        )
                    )
                    converted += 1
                    continue
        new_inits.append(init)

    del graph.initializer[:]
    graph.initializer.extend(new_inits)
    for node in reversed(cast_nodes):
        graph.node.insert(0, node)

    onnx.checker.check_model(model)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    onnx.save(model, str(out_path))
    print(f"  [w16] converted {converted} initializers -> {out_path.name} ({out_path.stat().st_size / 1e6:.1f} MB)")


def export_blendshapes(out_dir: Path, work_dir: Path) -> Path:
    """Convert MediaPipe face_blendshapes.tflite -> face_blendshapes_v2.onnx (Apache-2.0)."""
    import onnx

    print("\n=== MediaPipe Face Blendshapes V2 (Apache-2.0) ===")
    task_path = download(MEDIAPIPE_TASK_URL, work_dir / "face_landmarker.task")
    tflite_path = work_dir / "face_blendshapes.tflite"
    with zipfile.ZipFile(task_path) as zf:
        member = next(n for n in zf.namelist() if n.endswith("face_blendshapes.tflite"))
        with zf.open(member) as src, tflite_path.open("wb") as dst:
            shutil.copyfileobj(src, dst)

    raw_onnx = work_dir / "face_blendshapes_raw.onnx"
    subprocess.run(
        [
            sys.executable,
            "-m",
            "tf2onnx.convert",
            "--tflite",
            str(tflite_path),
            "--output",
            str(raw_onnx),
            "--opset",
            "17",
        ],
        check=True,
    )

    model = onnx.load(str(raw_onnx))
    graph = model.graph

    # Rename input/output to match cull-ml/src/expression.rs (`landmarks` -> `blendshapes`).
    old_in = graph.input[0].name
    old_out = graph.output[0].name
    graph.input[0].name = "landmarks"
    graph.output[0].name = "blendshapes"
    for node in graph.node:
        for i, name in enumerate(node.input):
            if name == old_in:
                node.input[i] = "landmarks"
        for i, name in enumerate(node.output):
            if name == old_out:
                node.output[i] = "blendshapes"

    # Drop redundant auto_pad only when explicit pads are already present; removing
    # auto_pad without pads would silently change SAME_UPPER padding into VALID (0).
    for node in graph.node:
        if node.op_type == "Conv":
            has_pads = any(a.name == "pads" for a in node.attribute)
            if has_pads:
                attrs = [a for a in node.attribute if a.name != "auto_pad"]
                if len(attrs) != len(node.attribute):
                    del node.attribute[:]
                    node.attribute.extend(attrs)

    onnx.checker.check_model(model)
    dest = out_dir / "face_blendshapes_v2.onnx"
    dest.parent.mkdir(parents=True, exist_ok=True)
    onnx.save(model, str(dest))
    print(f"  [done] {dest} ({dest.stat().st_size / 1e6:.2f} MB, sha256={sha256_file(dest)[:12]}...)")
    return dest


def export_retinaface(out_dir: Path, work_dir: Path) -> Path:
    """Export biubug6/Pytorch_Retinaface ResNet-50 -> retinaface-r50-w16.onnx (MIT)."""
    import torch
    import torch.nn as nn

    print("\n=== RetinaFace ResNet-50 (MIT) ===")
    weights_path = download(RETINAFACE_WEIGHTS_URL, work_dir / "detection_Resnet50_Final.pth")
    repo_dir = work_dir / "Pytorch_Retinaface"
    if not repo_dir.exists():
        subprocess.run(["git", "clone", RETINAFACE_REPO_URL, str(repo_dir)], check=True)
        subprocess.run(["git", "-C", str(repo_dir), "checkout", RETINAFACE_COMMIT], check=True)

    sys.path.insert(0, str(repo_dir))
    from data import cfg_re50
    from models.retinaface import RetinaFace

    net = RetinaFace(cfg=cfg_re50, phase="test")
    state = torch.load(str(weights_path), map_location="cpu", weights_only=False)
    if "state_dict" in state:
        state = state["state_dict"]
    cleaned = {k.removeprefix("module."): v for k, v in state.items()}
    net.load_state_dict(cleaned, strict=False)
    net.eval()

    class RetinaFaceWrapper(nn.Module):
        def __init__(self, inner: nn.Module) -> None:
            super().__init__()
            self.inner = inner

        def forward(self, x: torch.Tensor):
            loc, conf, landms = self.inner(x)
            return loc, conf, landms

    wrapper = RetinaFaceWrapper(net)
    dummy = torch.randn(1, 3, 640, 640, dtype=torch.float32)
    fp32_path = work_dir / "retinaface-r50-fp32.onnx"
    torch.onnx.export(
        wrapper,
        dummy,
        str(fp32_path),
        opset_version=17,
        input_names=["input"],
        output_names=["loc", "conf", "landms"],
        dynamic_axes={
            "input": {2: "height", 3: "width"},
            "loc": {1: "priors"},
            "conf": {1: "priors"},
            "landms": {1: "priors"},
        },
        do_constant_folding=True,
    )

    dest = out_dir / "retinaface-r50-w16.onnx"
    pack_weights_fp16(fp32_path, dest)
    print(f"  [done] {dest} ({dest.stat().st_size / 1e6:.2f} MB, sha256={sha256_file(dest)[:12]}...)")
    return dest


def export_rfdetr(out_dir: Path, work_dir: Path) -> Path:
    """Export Roboflow RF-DETR-Seg Small (384x384) -> rfdetr-seg-small-384-w16.onnx (Apache-2.0)."""
    import torch

    print("\n=== Roboflow RF-DETR-Seg Small (Apache-2.0) ===")
    from rfdetr import RFDETRSegSmall

    model = RFDETRSegSmall()
    torch_model = model.model.model
    torch_model.eval()
    if hasattr(torch_model, "export"):
        torch_model.export()

    dummy = torch.randn(1, 3, 384, 384, dtype=torch.float32)
    fp32_path = work_dir / "rfdetr-seg-small-384-fp32.onnx"
    torch.onnx.export(
        torch_model,
        dummy,
        str(fp32_path),
        opset_version=17,
        input_names=["input"],
        output_names=["dets", "labels", "masks"],
        do_constant_folding=True,
    )

    dest = out_dir / "rfdetr-seg-small-384-w16.onnx"
    pack_weights_fp16(fp32_path, dest)
    print(f"  [done] {dest} ({dest.stat().st_size / 1e6:.2f} MB, sha256={sha256_file(dest)[:12]}...)")
    return dest


def export_siglip2_text(out_dir: Path, work_dir: Path) -> Path:
    """
    Store the 256,000-row word table in int8 with one fp16 scale per row (565 -> 369 MB).
    The rest stays in fp16: a full int8 export loses much of the search quality.
    """
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    print("\n=== SigLIP 2 B/16-224 text (Apache-2.0) ===")
    model = onnx.load(str(download(SIGLIP2_TEXT_URL, work_dir / "siglip2-b16-text-fp16.onnx")))
    graph = model.graph
    table = max(graph.initializer, key=lambda t: np.prod(t.dims))
    at, gather = next((i, n) for i, n in enumerate(graph.node) if table.name in n.input)
    rows = numpy_helper.to_array(table).astype(np.float32)
    scale = np.abs(rows).max(axis=1, keepdims=True) / 127
    scale[scale == 0] = 1
    quantized = np.clip(np.round(rows / scale), -127, 127).astype(np.int8)
    ids, out = gather.input[1], gather.output[0]
    graph.initializer.remove(table)
    graph.node.remove(gather)
    graph.initializer.extend(
        [numpy_helper.from_array(quantized, "table_i8"), numpy_helper.from_array(scale.astype(np.float16), "table_scale")]
    )
    nodes = [
        helper.make_node("Gather", ["table_i8", ids], ["row_i8"]),
        helper.make_node("Gather", ["table_scale", ids], ["row_scale"]),
        helper.make_node("Cast", ["row_i8"], ["row_fp16"], to=TensorProto.FLOAT16),
        helper.make_node("Mul", ["row_fp16", "row_scale"], [out]),
    ]
    for i, node in enumerate(nodes):
        graph.node.insert(at + i, node)
    dest = out_dir / "siglip2-b16-text-fp16-i8.onnx"
    dest.parent.mkdir(parents=True, exist_ok=True)
    onnx.save(model, str(dest))
    print(f"  [done] {dest} ({dest.stat().st_size / 1e6:.2f} MB, sha256={sha256_file(dest)[:12]}...)")
    return dest


def export_dinov2(out_dir: Path, work_dir: Path) -> Path:
    print("\n=== Meta DINOv2 ViT-B/14 (Apache-2.0) ===")
    dest = out_dir / "dinov2-base-w16.onnx"
    pack_weights_fp16(download(DINOV2_URL, work_dir / "dinov2-base-fp32.onnx"), dest)
    return dest


def update_manifest(exported: dict[str, Path]) -> None:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    for entry in manifest["models"]:
        if entry["id"] in exported:
            p = exported[entry["id"]]
            entry["size"] = p.stat().st_size
            entry["sha256"] = sha256_file(p)
            print(f"  [manifest] updated {entry['id']}: size={entry['size']} sha256={entry['sha256'][:16]}...")
    MANIFEST_PATH.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description="Export selo's open-source ONNX models from upstream weights.")
    parser.add_argument(
        "--target",
        choices=["blendshapes", "retinaface", "rfdetr", "siglip2", "dinov2", "all"],
        default="all",
        help="Which model(s) to export (default: all)",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=ROOT / "models",
        help="Base output directory (default: models/; maximum models go to <out-dir>/maximum/)",
    )
    parser.add_argument(
        "--work-dir",
        type=Path,
        default=None,
        help="Optional persistent working/cache directory for intermediate downloads",
    )
    parser.add_argument(
        "--update-manifest",
        action="store_true",
        help="Update size and sha256 in models/manifest.json with the newly exported files",
    )
    args = parser.parse_args()

    tmp_ctx = None
    if args.work_dir:
        work_dir = args.work_dir.resolve()
        work_dir.mkdir(parents=True, exist_ok=True)
    else:
        tmp_ctx = tempfile.TemporaryDirectory(prefix="selo-export-")
        work_dir = Path(tmp_ctx.name)

    exported: dict[str, Path] = {}
    try:
        out_dir = args.out_dir.resolve()
        max_dir = out_dir / "maximum" if args.target == "all" else out_dir
        if args.target in ("blendshapes", "all"):
            exported["face-blendshapes"] = export_blendshapes(out_dir, work_dir)
        if args.target in ("retinaface", "all"):
            exported["retinaface-r50"] = export_retinaface(max_dir, work_dir)
        if args.target in ("rfdetr", "all"):
            exported["rfdetr-seg-s"] = export_rfdetr(max_dir, work_dir)
        if args.target in ("siglip2", "all"):
            exported["siglip2-text"] = export_siglip2_text(out_dir, work_dir)
        if args.target in ("dinov2", "all"):
            exported["dinov2-b14"] = export_dinov2(max_dir, work_dir)

        if args.update_manifest and exported:
            update_manifest(exported)
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()

    print("\nAll requested models exported successfully.")


if __name__ == "__main__":
    main()

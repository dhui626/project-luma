#!/usr/bin/env python3
"""
Public CC0 RAW Dataset Acquisition & Split Manifest Manager (Project Luma Section 14.2-14.3).

Queries `https://raw.pixls.us/json/getrepository.php?set=all` (CC0 1.0 Public Domain archive)
to download a diverse multi-camera real RAW evaluation corpus (Samsung S23 / smartphone DNGs,
Bayer & Linear DNGs, Sony ARW, Canon CR2/CR3, Nikon NEF, Fujifilm RAF, Panasonic RW2,
Olympus ORF, Pentax PEF) with SHA-256 verification and camera-isolated dev / val / held_out splits.
"""
from __future__ import annotations

import hashlib
import json
import re
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

RPU_INDEX_URL = "https://raw.pixls.us/json/getrepository.php?set=all"

# (label, make_sub, model_sub, mode_sub, ext_sub, split, max_count)
TARGET_QUOTAS = [
    ("samsung_s23_dng", "samsung", "s23", "", ".dng", "dev", 2),
    ("samsung_s23_sm", "samsung", "sm-s91", "", ".dng", "dev", 2),
    ("samsung_other_dng", "samsung", "", "", ".dng", "val", 2),
    ("google_pixel_dng", "google", "pixel", "", ".dng", "dev", 2),
    ("apple_iphone_dng", "apple", "iphone", "", ".dng", "val", 2),
    ("ricoh_dng", "ricoh", "", "", ".dng", "dev", 2),
    ("leica_dng", "leica", "", "", ".dng", "held_out", 2),
    ("dji_dng", "dji", "", "", ".dng", "val", 1),
    ("sony_arw", "sony", "", "", ".arw", "dev", 2),
    ("canon_cr2", "canon", "", "", ".cr2", "dev", 2),
    ("canon_cr3", "canon", "", "", ".cr3", "held_out", 1),
    ("nikon_nef", "nikon", "", "", ".nef", "val", 2),
    ("fuji_raf", "fujifilm", "", "", ".raf", "held_out", 1),
    ("panasonic_rw2", "panasonic", "", "", ".rw2", "val", 1),
    ("olympus_orf", "olympus", "", "", ".orf", "held_out", 1),
    ("pentax_pef", "pentax", "", "", ".pef", "held_out", 1),
]

HREF_RE = re.compile(r"href='([^']+)'")
SHA_RE = re.compile(r"title='sha256 Checksum'>([0-9a-fA-F]{64})<")
SIZE_RE = re.compile(r"\(([0-9.]+)MB\)")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_rpu_rows(data: list[list[Any]]) -> list[dict[str, Any]]:
    rows = []
    for row in data:
        if not isinstance(row, list) or len(row) < 8:
            continue
        make = str(row[0] or "").strip()
        model = str(row[1] or "").strip()
        remark = str(row[2] or "").strip()
        lic_html = str(row[5] or "")
        dl_html = str(row[7] or "")
        if "creativecommons.org/publicdomain/zero/1.0" not in lic_html.lower():
            continue
        m_href = HREF_RE.search(dl_html)
        if not m_href:
            continue
        raw_url = m_href.group(1).replace("\\/", "/")
        m_sha = SHA_RE.search(dl_html)
        m_sz = SIZE_RE.search(dl_html)
        size_mb = float(m_sz.group(1)) if m_sz else 999.0
        fname = raw_url.rsplit("/", 1)[-1]
        # Properly percent-encode path segment spaces/symbols
        parsed = urllib.parse.urlsplit(raw_url)
        safe_url = urllib.parse.urlunsplit((
            parsed.scheme,
            parsed.netloc,
            urllib.parse.quote(parsed.path, safe="/"),
            parsed.query,
            parsed.fragment,
        ))
        rows.append({
            "make": make,
            "model": model,
            "remark": remark,
            "filename": fname,
            "url": safe_url,
            "expected_sha256": m_sha.group(1).lower() if m_sha else None,
            "size_mb": size_mb,
            "date": str(row[6] or ""),
            "license": "CC0-1.0",
        })
    return rows


def fetch_rpu_corpus(dest_dir: Path, max_size_mb: float = 28.0) -> dict[str, Any]:
    dest_dir.mkdir(parents=True, exist_ok=True)
    files_dir = dest_dir / "files"
    files_dir.mkdir(parents=True, exist_ok=True)

    print(f"Fetching CC0 index from {RPU_INDEX_URL} ...")
    req = urllib.request.Request(RPU_INDEX_URL, headers={"User-Agent": "ProjectLumaEval/0.1"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        payload = json.loads(resp.read().decode("utf-8"))
    entries = parse_rpu_rows(payload.get("data", []))
    print(f"Found {len(entries)} CC0-1.0 RAW entries in raw.pixls.us archive.")

    # Prefer smaller files first within each quota so downloads stay snappy
    entries.sort(key=lambda e: e["size_mb"])

    selected: list[dict[str, Any]] = []
    used_urls: set[str] = set()
    used_models_per_split: dict[str, set[str]] = {"dev": set(), "val": set(), "held_out": set()}

    for label, make_sub, model_sub, mode_sub, ext_sub, split, limit in TARGET_QUOTAS:
        found = 0
        for item in entries:
            if found >= limit:
                break
            if item["url"] in used_urls or item["size_mb"] > max_size_mb:
                continue
            make_l = item["make"].lower()
            model_l = item["model"].lower()
            rem_l = item["remark"].lower()
            fn_l = item["filename"].lower()

            if make_sub and make_sub not in make_l and make_sub not in fn_l:
                continue
            if model_sub and model_sub not in model_l and model_sub not in fn_l:
                continue
            if mode_sub and mode_sub not in rem_l:
                continue
            if ext_sub and not fn_l.endswith(ext_sub):
                continue

            # Camera model isolation across splits
            other_splits = [s for s in ("dev", "val", "held_out") if s != split]
            model_key = f"{make_l}:{model_l}"
            if any(model_key in used_models_per_split[s] for s in other_splits):
                continue

            ext = Path(item["filename"]).suffix.lower()
            clean_model = re.sub(r"[^a-zA-Z0-9_-]+", "_", f"{item['make']}_{item['model']}").strip("_")
            safe_name = f"{split}_{label}_{found + 1}_{clean_model}{ext}"
            local_path = files_dir / safe_name
            try:
                if not local_path.exists():
                    print(
                        f"  [{split:<8}] {item['make']} {item['model']} ({item['remark']}) "
                        f"[{item['size_mb']:.1f} MB] -> {safe_name}"
                    )
                    dreq = urllib.request.Request(item["url"], headers={"User-Agent": "ProjectLumaEval/0.1"})
                    with urllib.request.urlopen(dreq, timeout=90) as r:
                        data = r.read()
                    if len(data) < 4096:
                        continue
                    local_path.write_bytes(data)

                sha = sha256_file(local_path)
                if item["expected_sha256"] and sha != item["expected_sha256"]:
                    print(f"    SHA-256 mismatch for {safe_name}, removing.")
                    local_path.unlink(missing_ok=True)
                    continue

                used_urls.add(item["url"])
                used_models_per_split[split].add(model_key)
                selected.append({
                    "label": label,
                    "split": split,
                    "make": item["make"],
                    "model": item["model"],
                    "remark": item["remark"],
                    "filename": safe_name,
                    "original_filename": item["filename"],
                    "license": "CC0-1.0",
                    "source_url": item["url"],
                    "size_bytes": local_path.stat().st_size,
                    "sha256": sha,
                })
                found += 1
            except Exception as exc:
                print(f"    Skipped {item['filename']}: {exc}")
                local_path.unlink(missing_ok=True)

    manifest = {
        "dataset": "Project Luma Public CC0 Real RAW Corpus",
        "source": "https://raw.pixls.us/ (CC0 1.0 Public Domain)",
        "total_files": len(selected),
        "splits": {
            "dev": sum(1 for x in selected if x["split"] == "dev"),
            "val": sum(1 for x in selected if x["split"] == "val"),
            "held_out": sum(1 for x in selected if x["split"] == "held_out"),
        },
        "files": selected,
    }
    (dest_dir / "real_raw_manifest.json").write_text(json.dumps(manifest, indent=2))
    print(f"Completed: {len(selected)} verified CC0 RAW files -> {dest_dir / 'real_raw_manifest.json'}")
    return manifest


if __name__ == "__main__":
    dest = Path(__file__).resolve().parent.parent / "research" / "datasets"
    fetch_rpu_corpus(dest)

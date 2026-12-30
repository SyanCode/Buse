"""Flattens the OrcaSlicer profiles Buse needs, because the slicer's command line expects each
file to be complete.

Usage: python3 -I tools/flatten_profiles.py <OrcaSlicer checkout> crates/slicer/profiles
"""

import json
import sys
from pathlib import Path

MACHINE = "Bambu Lab A1 mini 0.4 nozzle"
PROCESSES = {
    "draft": "0.24mm Draft @BBL A1M",
    "standard": "0.20mm Standard @BBL A1M",
}
FILAMENTS = {
    "pla": "Generic PLA @BBL A1M",
    "pla-matte": "Bambu PLA Matte @BBL A1M",
    "pla-silk": "Generic PLA Silk @BBL A1M",
    "petg": "Generic PETG @BBL A1M",
    "petg-hf": "Bambu PETG HF @BBL A1M",
    "tpu": "Generic TPU @BBL A1M",
}


def load(folder):
    profiles = {}
    for path in folder.rglob("*.json"):
        profile = json.loads(path.read_text(encoding="utf-8"))
        if "name" in profile:
            profiles[profile["name"]] = profile
    return profiles


def flatten(profiles, name):
    profile = dict(profiles[name])
    result = {}
    parent = profile.pop("inherits", "")
    if parent:
        result.update(flatten(profiles, parent))
    for template in profile.pop("include", []):
        extra = flatten(profiles, template)
        for key in ("name", "type", "from", "instantiation", "setting_id"):
            extra.pop(key, None)
        result.update(extra)
    result.update(profile)
    return result


def main():
    source = Path(sys.argv[1]) / "resources" / "profiles" / "BBL"
    target = Path(sys.argv[2])
    target.mkdir(parents=True, exist_ok=True)
    jobs = [("machine", {"machine": MACHINE}), ("process", PROCESSES), ("filament", FILAMENTS)]
    for kind, wanted in jobs:
        profiles = load(source / kind)
        for short, name in wanted.items():
            flat = flatten(profiles, name)
            prefix = "" if kind == "machine" else f"{kind}-"
            path = target / f"{prefix}{short}.json"
            text = json.dumps(flat, ensure_ascii=False, indent=1, sort_keys=True)
            path.write_text(text + "\n", encoding="utf-8", newline="\n")


main()

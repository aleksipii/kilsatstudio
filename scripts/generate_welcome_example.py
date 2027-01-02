#!/usr/bin/env python3
"""Builds examples/tervetuloa.kilsat, the project the app opens at first launch.

Composes original artwork already in the repository (two Tikku-ukkostudio
characters and the café background); no downloads. The output is deterministic.
"""
import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACK = ROOT / "examples" / "stick-studio"
OUT = ROOT / "examples" / "tervetuloa.kilsat"

# Name, cast file, offset from the canvas centre line (negative is left).
CAST = [("AINO", "aino", -430), ("MIKKO", "mikko", 430)]
VOICE = "voice: {provider: piper, preset: piper_harri, language: fi-fi, speed: 1.0}"
SCENES = [
    (
        "scene_1",
        10,
        [
            "{type: emotion, actor: AINO, at: 0, value: happy}",
            "{type: gesture, actor: AINO, at: 0.4, value: wave, duration: 1.6}",
            "{type: speak, actor: AINO, at: 1, text: Hei! Tervetuloa Koeta Studioon.}",
            "{type: emotion, actor: MIKKO, at: 5, value: happy}",
            "{type: speak, actor: MIKKO, at: 5.5, text: Tämä on esimerkki. Kokeile muuttaa jotakin!}",
        ],
    ),
    (
        "scene_2",
        10,
        [
            "{type: speak, actor: MIKKO, at: 0.5, text: Kirjoita repliikki ja katso se heti.}",
            "{type: move, actor: AINO, at: 3, x: 1130, y: 756, duration: 2}",
            "{type: emotion, actor: AINO, at: 5, value: happy}",
            "{type: speak, actor: AINO, at: 5.5, text: 'Kun olet valmis, tallenna työ ja vie video.'}",
        ],
    ),
]


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def character(name, file):
    """The `characters:` entry of a cast project, with a Finnish voice."""
    source = read(PACK / "cast" / f"{file}.kilsat")["source"]
    start = source.index(f"\n  {name}:\n") + 1
    block = source[start : source.index("\nscenes:")].rstrip()
    return block.replace("    default_pose: idle\n", f"    default_pose: idle\n    {VOICE}\n")


def script():
    lines = ["project: {title: Tervetuloa, fps: 24, width: 1920, height: 1080}", "characters:"]
    lines += [character(name, file) for name, file, _ in CAST]
    lines.append("scenes:")
    for scene_id, duration, events in SCENES:
        lines += [
            f"  - id: {scene_id}",
            f"    duration: {duration}",
            "    composition:",
            "      background_color: '#eddec9'",
            "      layers:",
        ]
        lines += [f"        {name}: {{z: {z}, visible: true}}" for z, (name, _, _) in enumerate(CAST)]
        lines.append("      actor_tracks:")
        for name, _, x in CAST:
            lines.append(f"        {name}:")
            lines.append(f"          - {{at: 0, x: {x}, y: -20, scale_x: 1.7, scale_y: 1.7}}")
        lines += [
            "      gaze_tracks:",
            "        AINO: [{at: 0, target: MIKKO}]",
            "        MIKKO: [{at: 0, target: AINO}]",
            "    events:",
        ]
        lines += [f"      - {event}" for event in events]
    return "\n".join(lines) + "\n"


def main():
    background = read(PACK / "backgrounds" / "kahvila.kilsat")
    art = copy.deepcopy(background["art"])
    layers = []
    for scene_id, _, _ in SCENES:
        for layer in background["art"]["layers"]:
            layer = copy.deepcopy(layer)
            layer["id"] = f"{scene_id}_{layer['id']}"
            layer["scene_id"] = scene_id
            layers.append(layer)
    art["layers"] = layers
    project = {
        "format_version": background["format_version"],
        "source": script(),
        "assets": background["assets"],
        "art": art,
    }
    OUT.write_text(json.dumps(project, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

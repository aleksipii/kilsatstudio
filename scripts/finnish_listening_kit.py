#!/usr/bin/env python3
"""K03: WAVs and a review sheet for a fixed Finnish sentence set.

Uses only an installed speech bundle (Piper Harri) and this checkout. Nothing is
downloaded and nothing is played. Listening is left to a person.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SENTENCES = ROOT / "tests/fixtures/finnish-listening.txt"


def cargo_target():
    return Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()


def piper_profile(bundle, cache):
    """The same Piper profile the app writes for its bundled engine."""
    entry = json.loads((bundle / "speech-bundle.json").read_text("utf-8"))["piper"]
    profile = {
        "executable": str(bundle / entry["executable"]),
        "model_path": str(bundle / entry["model"]),
        "config_path": str(bundle / entry["config"]),
        "cache_directory": str(cache),
        "preset": entry["preset"],
        "model_version": entry["model_version"],
        "environment_identity": entry["environment_identity"],
        "timeout_seconds": 180,
    }
    for key in ("executable", "model_path", "config_path"):
        if not Path(profile[key]).is_file():
            raise SystemExit(f"speech bundle is missing {profile[key]}")
    return profile


def review_sheet(rows, profile):
    lines = [
        "# K03 – suomen puheen kuuntelulista",
        "",
        f"Ääni: {profile['preset']} ({profile['model_version']})",
        "",
        "Kuuntele jokainen WAV. Merkitse Tulos: ok tai virhe. Kirjaa virheeseen sana ja",
        "se, mitä kuulit. Lisää myös, jos Lausutaan-sarake itsessään on väärää suomea.",
        "Suu-sarake kertoo vain, että tekstiarvio tuottaa suun muotoja, ei niiden laatua.",
        "",
        "Kuuntelija: ____  Päivä: ____  Kaiuttimet/kuulokkeet: ____",
        "",
        "| ID | Kohde | Kirjoitettu (tekstitys) | Lausutaan | Suu | Tulos | Havainto |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for ident, focus, written, spoken, mouth in rows:
        cells = [f"[{ident}]({ident}.wav)", focus, written, spoken, mouth, "", ""]
        lines.append("| " + " | ".join(c.replace("|", "/") for c in cells) + " |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle", type=Path, required=True, help="installed speech folder")
    parser.add_argument("--output", type=Path, required=True, help="new folder for the kit")
    parser.add_argument("--sentences", type=Path, default=SENTENCES)
    args = parser.parse_args()
    bundle = args.bundle.resolve()
    output = args.output.resolve()
    if output.exists():
        raise SystemExit("--output must be a new folder; earlier reviews are never overwritten")
    subprocess.run(
        ["cargo", "build", "-q", "-p", "motion-tts", "--bin", "finnish_speech"],
        cwd=ROOT,
        check=True,
    )
    spoken = subprocess.run(
        ["cargo", "run", "-q", "-p", "motion-lipsync", "--example", "finnish_spoken", "--",
         str(args.sentences.resolve())],
        cwd=ROOT,
        check=True,
        capture_output=True,
        encoding="utf-8",
    ).stdout
    rows = [line.split("\t") for line in spoken.splitlines()]
    if not rows:
        raise SystemExit("the sentence set is empty")
    probe = cargo_target() / "debug/finnish_speech"
    with tempfile.TemporaryDirectory() as temporary:
        work = Path(temporary).resolve()
        profile = piper_profile(bundle, work / "cache")
        profile_path = work / "piper.json"
        profile_path.write_text(json.dumps(profile), "utf-8")
        output.mkdir(parents=True)
        for ident, _, _, text, _ in rows:
            if not ident.isalnum():
                raise SystemExit(f"sentence id must be letters and digits: {ident}")
            source = work / f"{ident}.txt"
            source.write_text(text, "utf-8")
            report = output / "reports" / f"{ident}.json"
            subprocess.run(
                [str(probe), "--piper-config", str(profile_path), "--text-file", str(source),
                 "--report", str(report), "--allow-local-inference"],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            audio = json.loads(report.read_text("utf-8"))["audio_path"]
            shutil.copyfile(audio, output / f"{ident}.wav")
    (output / "review.md").write_text(review_sheet(rows, profile), "utf-8")
    print(f"{len(rows)} WAV files and review.md in {output}. Human listening is still open.")


if __name__ == "__main__":
    sys.exit(main())

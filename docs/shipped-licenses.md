# Shipped licence record (K11)

The record is [licenses/shipped-components.json](../licenses/shipped-components.json): revision,
terms and notice for everything a package ships, the known notice gaps and the seven owner
decisions. `distribution_approved` stays `false`. Recording a term is not a legal conclusion.

## What is enforced

`scripts/package_macos.py` refuses to build, and `scripts/package_audit.py` marks the package
invalid, when:

- a speech bundle file belongs to no recorded component,
- a Python distribution is unrecorded, has another version, or has no licence text,
- a model, voice, runtime or tool revision differs from the pinned one,
- a required notice is missing, or
- a Rust crate without a licence text is not listed as a gap.

```sh
python3 scripts/license_record.py check --speech-bundle /absolute/speech
python3 scripts/license_record.py check --distribution   # exits 1 while anything is open
```

The speech build installs the transitive versions in
[constraints.txt](../services/speech-bundle/constraints.txt). To change a version, change the
record and the constraints together and check the new licence texts.

## The seven open items

Upstream pages were read on 2026-12-29. Bundle statements come from a bundle built from the
current manifest (99 Python distributions). "Owner" lines are decisions nobody has made.

### 1. Kokoro per-voice rights

- Verified: the model card at revision `f3ff3571…` is tagged `apache-2.0` and its SHA-256 matches
  the one in `english-voices.json`. That revision has no `LICENSE` file. `VOICES.md` grades the
  voices and states no per-voice licence, speaker consent or provenance. The model card says the
  training data includes synthetic audio from closed TTS providers and CC BY audio (Koniwa,
  SIWIS); the CC BY attribution is now in `NOTICE`.
- Owner: whether the model card tag is enough for redistributing 28 voice tensors.
- Exclude: package without `--speech-bundle`. Single voices cannot yet be excluded.

### 2. Piper GPL-3.0 source obligation (and the Finnish voice)

- Verified: `piper-tts` 1.8.0 declares GPL-3.0-or-later and its licence text ships. The app holds
  wheel binaries and no corresponding source or written offer.
- Verified: the harri `MODEL_CARD` names a CC0 dataset and says it was finetuned from the en_US
  `lessac` voice. The lessac card at the same revision points to the
  [Blizzard 2013 licence](https://www.cstr.ed.ac.uk/projects/blizzard/2013/lessac_blizzard2013/license.html),
  a research licence that excludes commercial use of those materials. Whether that reaches the
  finetuned harri voice is not established here.
- Owner: how to offer the source; whether to ship the harri voice at all.
- Exclude: `python3 scripts/license_record.py prune SPEECH NEW_DIR --exclude piper`. This removes
  the voice, the engine and Piper's eSpeak copy. English speech stays; no Finnish voice is bundled.

### 3. eSpeak NG

- Verified: two copies, in `espeakng-loader` 0.2.4 (used by Kokoro through `phonemizer-fork`,
  itself GPL-3.0-or-later) and inside `piper-tts`. The loader's MIT licence covers its own code.
  The GPL-3.0 text is now shipped independently of Piper. The exact eSpeak NG source commit of
  the shipped library is not recorded.
- Owner: source offer, and whether GPL components may ship with the app.
- Exclude: omit the speech bundle. Pruning Piper removes only one copy, because Kokoro imports
  the other.

### 4. FFmpeg binary and build configuration

- Verified: the current local bundle has no FFmpeg. The optional add-on is built from pinned
  sources with `--enable-gpl --enable-libx264` and writes `SOURCES.txt` and licence texts; the
  record requires all of them. [ffmpeg.org](https://ffmpeg.org/legal.html) states that GPL parts
  put all of FFmpeg under the GPL.
- Not verified: no built FFmpeg bundle was inspected for this record. Patent questions were not
  assessed.
- Owner: hosting the corresponding source.
- Exclude: do not run `add_ffmpeg_to_speech_bundle.py`, or `prune --exclude ffmpeg`.

### 5. Native libraries in the wheels

- Verified: the bundle carries native code from Torch (including `libomp`), NumPy (OpenBLAS,
  libgfortran, libquadmath, libgcc), onnxruntime, eSpeak NG, spaCy and Rust extensions. NumPy's
  `LICENSE.txt` covers its libraries. onnxruntime's licence and third-party notices were missing
  from the wheel and are now supplied, as are the texts for the CPython build's native libraries
  (from the matching `full` release archive, SHA-256 checked).
- Open notice gaps: `libomp`, and the crates statically linked into `hf-xet`, `kernels`,
  `pydantic-core`, `rpds-py`, `safetensors` and `tokenizers`.
- Owner: accept the gaps for local use only, or have them collected before distribution.
- Exclude: omit the speech bundle.

### 6. Anton and CMUdict

- Verified: `Anton-OFL.txt`/`NOTICE` carry the upstream OFL 1.1; the CMUdict licence equals
  upstream BSD-2-Clause. CMUdict's notice was **not** in earlier packages; it is in `NOTICE` now.
- Owner: approve both.
- Exclude: `KOETA_EXCLUDE="anton cmudict" scripts/build_release_app.sh OUTPUT [SPEECH]`. The
  package step checks that the executables no longer embed the asset. Without Anton, captions
  report an error. Without CMUdict, English lip sync uses the fallback rules only.

### 7. Transitive dependency audit

- Verified: Rust licence texts are generated from the locked graph; `block` 0.1.6 and `dispatch`
  0.2.0 have none anywhere upstream. Python terms are what each package declares, not a review of
  its contents.
- Owner: who reviews, and whether declared metadata is enough.
- Exclude: omitting the speech bundle removes the Python graph. Rust crates stay.

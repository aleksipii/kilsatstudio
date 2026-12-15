#!/usr/bin/env python3
"""Synthesize sentences with local Kokoro and record the model's word timings.

Run with the managed profile's Python (see docs/managed-kokoro.md). Offline: the
network is disabled before any import. For each sentence N it writes N.wav (24 kHz
mono, 16-bit) and N.json with the words and the timings Kokoro's duration head
predicted (provenance "model_predicted": these are the durations the audio was
generated from, NOT an independent forced alignment and not a perceptual reference).
"""
import argparse, json, sys, wave
from pathlib import Path

RUNTIME = Path(__file__).resolve().parents[1] / 'services' / 'kokoro-runtime'
sys.path.insert(0, str(RUNTIME))
import runtime  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--profile', required=True, type=Path)
    ap.add_argument('--voice', default='af_heart')
    ap.add_argument('--language', default='en-us', choices=['en-us', 'en-gb'])
    ap.add_argument('--sentences', required=True, type=Path, help='UTF-8 file, one sentence per line')
    ap.add_argument('--output', required=True, type=Path, help='new directory')
    a = ap.parse_args()
    a.output.mkdir(parents=True)
    profile = json.loads((a.profile / 'profile.json').read_text())
    runtime.disable_network()
    import numpy as np, torch
    from kokoro import KModel, KPipeline
    model = KModel(repo_id='hexgrad/Kokoro-82M', config=profile['config'], model=profile['model']).to('cpu').eval()
    pipe = KPipeline(lang_code={'en-us': 'a', 'en-gb': 'b'}[a.language], repo_id='hexgrad/Kokoro-82M', model=model, device='cpu')
    voice = torch.load(Path(profile['voices']) / f'{a.voice}.pt', map_location='cpu', weights_only=True)
    for n, text in enumerate(l.strip() for l in a.sentences.read_text().splitlines() if l.strip()):
        chunks, words, offset = [], [], 0.0
        with torch.inference_mode():
            for r in pipe(text, voice=voice, speed=1.0):
                audio = r.audio.detach().cpu().numpy()
                for t in r.tokens or []:
                    if t.start_ts is None or t.end_ts is None or not t.text.strip():
                        continue
                    words.append({'text': t.text, 'start': offset + float(t.start_ts), 'end': offset + float(t.end_ts)})
                chunks.append(audio)
                offset += len(audio) / 24000
        pcm = (np.clip(np.concatenate(chunks), -1, 1) * 32767).astype('<i2')
        with wave.open(str(a.output / f'{n:03d}.wav'), 'wb') as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(24000); w.writeframes(pcm.tobytes())
        (a.output / f'{n:03d}.json').write_text(json.dumps(
            {'text': text, 'voice': a.voice, 'language': a.language, 'samples': len(pcm),
             'provenance': 'model_predicted', 'words': words}, indent=1))
        print(n, len(pcm) / 24000, len(words), flush=True)


main()

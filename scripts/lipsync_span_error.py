#!/usr/bin/env python3
"""Mouth-track timing error against Kokoro's predicted word timings (24 kHz clock).

Inputs: directories written by scripts/kokoro_word_timing.py (N.wav + N.json with
model-predicted word times) and by crates/motion-lipsync/examples/lipsync_compare
(--out, one N.json per WAV with the app's estimated mouth tracks as sample cues).
For each utterance and track it reports speech onset and offset error (app mouth
first/last non-rest cue minus the model's first/last word time, in ms) and, over
the model's words, the fraction of word time with the mouth open and, over pauses of
at least 80 ms between words, the fraction with the mouth closed.

What this is NOT: the reference is the duration prediction Kokoro generated the audio
from. It is not an independent forced alignment and not a perceptual judgement, and it
checks utterance boundaries and word-level openness, not individual viseme changes.
"""
import json, sys
from pathlib import Path

RATE = 24000


def pct(values, q):
    v = sorted(values)
    if not v:
        return float('nan')
    k = (len(v) - 1) * q
    lo, hi = int(k), min(int(k) + 1, len(v) - 1)
    return v[lo] + (v[hi] - v[lo]) * (k - lo)


def main(pairs):
    rows = {}
    model_vs_env = {'on': [], 'off': []}
    for ref_dir, cmp_dir in pairs:
        for ref_file in sorted(Path(ref_dir).glob('*.json')):
            ref = json.loads(ref_file.read_text())
            cmp = json.loads((Path(cmp_dir) / ref_file.name).read_text())
            words = [w for w in ref['words'] if any(c.isalnum() for c in w['text'])]
            t0, t1 = words[0]['start'], words[-1]['end']
            voiced = cmp['envelope']['voiced']
            model_vs_env['on'].append((t0 - voiced[0]['start'] / RATE) * 1000)
            model_vs_env['off'].append((t1 - voiced[-1]['end'] / RATE) * 1000)
            pauses = [(a['end'], b['start']) for a, b in zip(words, words[1:]) if b['start'] - a['end'] >= 0.08]
            for track in cmp['tracks']:
                cues = [c for c in track['cues'] if c['shape'] != 'X']
                if not cues:
                    continue
                on = cues[0]['start_sample'] / RATE
                off = cues[-1]['end_sample'] / RATE

                def open_fraction(a, b):
                    total = sum(max(0.0, min(b, c['end_sample'] / RATE) - max(a, c['start_sample'] / RATE)) for c in cues)
                    return total / (b - a) if b > a else float('nan')
                r = rows.setdefault(track['name'], {'on': [], 'off': [], 'word_open': [], 'pause_closed': []})
                r['on'].append((on - t0) * 1000)
                r['off'].append((off - t1) * 1000)
                r['word_open'].extend(open_fraction(w['start'], w['end']) for w in words)
                r['pause_closed'].extend(1 - open_fraction(a, b) for a, b in pauses)
    on, off = model_vs_env['on'], model_vs_env['off']
    print(f"sanity, model word times minus audio energy-envelope span (n={len(on)}): "
          f"onset mean {sum(on)/len(on):+.0f} ms, offset mean {sum(off)/len(off):+.0f} ms "
          f"(p95 |e| {pct([abs(x) for x in on], .95):.0f} / {pct([abs(x) for x in off], .95):.0f})")
    for name, r in rows.items():
        a_on = [abs(x) for x in r['on']]
        a_off = [abs(x) for x in r['off']]
        both = a_on + a_off
        print(f"{name}: n={len(r['on'])} utterances")
        print(f"  onset error ms:  p50 |e|={pct(a_on, .5):.0f}  p95 |e|={pct(a_on, .95):.0f}  max={max(a_on):.0f}  mean signed={sum(r['on'])/len(r['on']):+.0f}")
        print(f"  offset error ms: p50 |e|={pct(a_off, .5):.0f}  p95 |e|={pct(a_off, .95):.0f}  max={max(a_off):.0f}  mean signed={sum(r['off'])/len(r['off']):+.0f}")
        print(f"  onset+offset pooled: p50={pct(both, .5):.0f} p95={pct(both, .95):.0f}")
        wo = [x for x in r['word_open'] if x == x]
        pc = [x for x in r['pause_closed'] if x == x]
        print(f"  mouth open during words: mean {sum(wo)/len(wo):.3f} (n={len(wo)}); closed during pauses>=80ms: mean {sum(pc)/max(len(pc),1):.3f} (n={len(pc)})")


if __name__ == '__main__':
    args = sys.argv[1:]
    if not args or len(args) % 2:
        sys.exit('usage: lipsync_span_error.py REF_DIR CMP_DIR [REF_DIR CMP_DIR ...]')
    main(list(zip(args[::2], args[1::2])))

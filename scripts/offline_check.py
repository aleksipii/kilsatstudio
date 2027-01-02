#!/usr/bin/env python3
"""Export Finnish and English speech from a packaged app with the network denied.

Runs `Koeta Studio.app --offline-check` under sandbox-exec, in an empty temporary
HOME with a minimal environment. Only that process tree is restricted; no system
setting changes. Inside the sandbox it cannot open any network connection, cannot
read the real home folder, /opt/homebrew or /usr/local (apart from the app and the
work folder) and can write only to the work folder. ffprobe and FFmpeg verify the
results outside the sandbox.

Usage: python3 scripts/offline_check.py --app "/path/Koeta Studio.app" [--ffmpeg PATH]

Without FFmpeg in the app's speech bundle the app writes PNG frames and scene.wav.
--ffmpeg PATH adds MP4 with an FFmpeg from this Mac, which the report marks as
not packaged.
"""
import argparse
import array
import json
import math
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import wave

SANDBOX = '/usr/bin/sandbox-exec'
STORIES = Path(__file__).resolve().parent / 'offline'
# (story file, engine cache under the temporary HOME that must have produced speech)
LANGUAGES = (('story-fi.yaml', 'piper-cache'), ('story-en.yaml', 'kokoro-cache'))
CACHES = 'Library/Application Support/Kilsat Studio/Bundled speech'
# A spoken line must be louder than this RMS in 16-bit units (about -50 dBFS).
MIN_RMS = 100.0
FORBIDDEN = ('/opt/homebrew', '/usr/local', '/opt/local', '/Library/Frameworks')


class CheckError(Exception):
    pass


def quoted(path):
    text = str(path)
    if '"' in text or '\\' in text or '\n' in text:
        raise CheckError(f'path cannot be used in a sandbox profile: {text!r}')
    return f'"{text}"'


def sandbox_profile(app, work, home, extra_read=()):
    """Later rules override earlier ones, so the allowances come last."""
    denied = ' '.join(f'(subpath {quoted(p)})' for p in (home, *FORBIDDEN))
    allowed = ' '.join(f'(subpath {quoted(p)})' for p in (app, work, *extra_read))
    return ('(version 1)\n(allow default)\n(deny network*)\n'
            f'(deny file-read-data {denied})\n(allow file-read-data {allowed})\n'
            f'(deny file-write*)\n(allow file-write* (subpath {quoted(work)}) (subpath "/dev"))\n')


def network_blocked(profile, python, env):
    """A local listener: reachable without the sandbox, unreachable inside it."""
    with socket.socket() as server:
        server.bind(('127.0.0.1', 0))
        server.listen(4)
        code = ('import socket,sys\n'
                's=socket.socket(); s.settimeout(5)\n'
                f'sys.exit(0 if s.connect_ex(("127.0.0.1",{server.getsockname()[1]}))==0 else 3)')
        command = [str(python), '-I', '-B', '-c', code]
        open_ = subprocess.run(command, env=env, timeout=60, capture_output=True)
        closed = subprocess.run([SANDBOX, '-p', profile, *command], env=env, timeout=60, capture_output=True)
    if open_.returncode != 0:
        raise CheckError(f'network control failed outside the sandbox: {open_.stderr.decode()[-500:]}')
    if closed.returncode != 3:
        raise CheckError(f'the sandbox did not deny the connection (exit {closed.returncode}): '
                         f'{closed.stderr.decode()[-500:]}')


def rms(samples):
    return math.sqrt(sum(s * s for s in samples) / len(samples)) if samples else 0.0


def read_wav(path):
    with wave.open(str(path), 'rb') as stream:
        if stream.getsampwidth() != 2:
            raise CheckError(f'{path}: expected 16-bit PCM')
        samples = array.array('h', stream.readframes(stream.getnframes()))
        return samples, stream.getframerate(), stream.getnchannels()


def line_levels(samples, rate, channels, manifest, label):
    """RMS of every dialogue line's own interval; silence or a missing line fails."""
    lines = manifest['dialogue']
    if not lines:
        raise CheckError(f'{label}: the export has no dialogue')
    scale = rate * channels / manifest['sample_rate']
    levels = []
    for line in lines:
        start = int(line['start_frame'] * scale)
        level = rms(samples[start:start + int(line['duration_frames'] * scale)])
        if level < MIN_RMS:
            raise CheckError(f'{label}: line of {line["actor"]} is silent (RMS {level:.1f})')
        levels.append(round(level))
    return levels


def tool_output(command):
    result = subprocess.run(command, capture_output=True, timeout=300)
    if result.returncode != 0:
        raise CheckError(f'{Path(command[0]).name} failed: {result.stderr.decode(errors="replace")[-500:]}')
    return result.stdout


def probe(ffprobe, path):
    return json.loads(tool_output([ffprobe, '-v', 'error', '-count_frames', '-show_entries',
                                   'stream=codec_type,codec_name,width,height,sample_rate,channels,duration,nb_read_frames',
                                   '-of', 'json', str(path)]))['streams']


def verify_export(export, ffprobe, ffmpeg):
    folder = Path(export['path'])
    manifest = json.loads((folder / 'scene.json').read_text(encoding='utf-8'))
    if export['lines'] < 1 or len(manifest['dialogue']) != export['lines']:
        raise CheckError(f'{folder}: {len(manifest["dialogue"])} of {export["lines"]} lines in the export')
    samples, rate, channels = read_wav(folder / 'scene.wav')
    seconds = manifest['total_frames'] / manifest['sample_rate']
    if abs(len(samples) / channels / rate - seconds) > 0.001:
        raise CheckError(f'{folder}: scene.wav length differs from the manifest')
    result = {'seconds': round(seconds, 3), 'lines': export['lines'],
              'wav_line_rms': line_levels(samples, rate, channels, manifest, str(folder / 'scene.wav'))}
    audio = probe(ffprobe, folder / 'scene.wav')
    if [s['codec_type'] for s in audio] != ['audio']:
        raise CheckError(f'{folder}: ffprobe does not see one audio stream in scene.wav')
    if export['format'] == 'png':
        frames = sorted(folder.glob('frame_*.png'))
        expected = json.loads((folder / 'manifest.json').read_text(encoding='utf-8'))
        fps = expected.get('fps')
        if not frames or (fps and abs(len(frames) / fps - seconds) > 1 / fps + 1e-6):
            raise CheckError(f'{folder}: {len(frames)} frames do not cover {seconds:.3f} s')
        image = probe(ffprobe, frames[len(frames) // 2])[0]
        result.update(frames=len(frames), size=f'{image["width"]}x{image["height"]}')
        return result
    video = folder / 'scene.mp4'
    streams = {s['codec_type']: s for s in probe(ffprobe, video)}
    if set(streams) != {'video', 'audio'}:
        raise CheckError(f'{video}: needs one video and one audio stream')
    for kind, stream in streams.items():
        if abs(float(stream['duration']) - seconds) > 0.1:
            raise CheckError(f'{video}: {kind} lasts {stream["duration"]} s, expected {seconds:.3f} s')
    decoded = array.array('h', tool_output([ffmpeg, '-v', 'error', '-i', str(video), '-map', '0:a:0',
                                            '-ac', '1', '-ar', '24000', '-f', 's16le', '-']))
    result.update(frames=int(streams['video']['nb_read_frames']),
                  size=f'{streams["video"]["width"]}x{streams["video"]["height"]}',
                  codecs=f'{streams["video"]["codec_name"]}+{streams["audio"]["codec_name"]}',
                  mp4_line_rms=line_levels(decoded, 24000, 1, manifest, str(video)))
    return result


def inside(path, root):
    path = os.path.realpath(path)
    return path == str(root) or path.startswith(str(root) + os.sep)


def run(app, work, ffprobe, ffmpeg=None, verify_ffmpeg=None):
    """One offline run of the packaged app. ffmpeg is an unpackaged encoder, if any."""
    app, work = Path(os.path.realpath(app)), Path(os.path.realpath(work))
    binary = app / 'Contents/MacOS/studio-desktop'
    speech = app / 'Contents/Resources/speech'
    if not binary.is_file() or not (speech / 'speech-bundle.json').is_file():
        raise CheckError(f'not a packaged app with bundled speech: {app}')
    home, temporary = work / 'home', work / 'tmp'
    for directory in (home, temporary, work / 'stories', work / 'out'):
        directory.mkdir()
    stories = []
    for name, _ in LANGUAGES:
        shutil.copy(STORIES / name, work / 'stories' / name)
        stories.append(str(work / 'stories' / name))
    env = {'HOME': str(home), 'TMPDIR': str(temporary), 'PATH': '/usr/bin:/bin', 'LANG': 'en_US.UTF-8'}
    real_home = os.path.realpath(Path.home())
    extra = []
    if ffmpeg:
        # A Homebrew FFmpeg needs its libraries; nothing else is opened for it.
        ffmpeg = os.path.realpath(ffmpeg)
        extra.append('/opt/homebrew' if ffmpeg.startswith('/opt/homebrew/') else str(Path(ffmpeg).parent))
    profile = sandbox_profile(app, work, real_home, extra)
    network_blocked(profile, speech / 'python/bin/python3.12', env)
    launches = {}
    # "first" starts from the empty HOME; "next" finds what the first one left there.
    for launch in ('first', 'next'):
        command = [SANDBOX, '-p', profile, str(binary), '--offline-check', str(work / 'out' / launch),
                   *(['--ffmpeg', ffmpeg] if ffmpeg else []), *stories]
        result = subprocess.run(command, env=env, cwd=work, capture_output=True, timeout=1800)
        if result.returncode != 0:
            raise CheckError(f'the app failed on the {launch} launch (exit {result.returncode}): '
                             f'{result.stderr.decode(errors="replace")[-2000:]}')
        reports = [json.loads(line) for line in result.stdout.decode().splitlines() if line.startswith('{')]
        launches[launch] = verify_launch(reports, app, home, ffmpeg, ffprobe, verify_ffmpeg)
    return {'app': str(app), 'external_ffmpeg': ffmpeg, 'network': 'denied by sandbox-exec (control passed)',
            'launches': launches}


def verify_launch(reports, app, home, ffmpeg, ffprobe, verify_ffmpeg):
    if len(reports) != len(LANGUAGES):
        raise CheckError(f'expected {len(LANGUAGES)} reports, got {len(reports)}')
    languages = {}
    for (name, cache), report in zip(LANGUAGES, reports):
        for key in ('python', 'runtime'):
            if not inside(report[key], app):
                raise CheckError(f'{key} is not inside the app: {report[key]}')
        if report['ffmpeg'] and not ffmpeg and not inside(report['ffmpeg'], app):
            raise CheckError(f'FFmpeg is not inside the app: {report["ffmpeg"]}')
        if not list((home / CACHES / cache).rglob('*.wav')):
            raise CheckError(f'{name}: {cache} holds no synthesized speech')
        exports = [{'format': e['format'], **verify_export(e, ffprobe, verify_ffmpeg)} for e in report['exports']]
        if not exports:
            raise CheckError(f'{name}: nothing was exported')
        languages[name] = {'bundle_id': report['bundle_id'], 'app_seconds': report['seconds'],
                           'ffmpeg_bundled': report['ffmpeg_bundled'], 'exports': exports}
    return languages


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--app', type=Path, required=True)
    parser.add_argument('--work', type=Path, help='new empty folder to keep the outputs in')
    parser.add_argument('--ffmpeg', type=Path, help='unpackaged FFmpeg for MP4 export')
    parser.add_argument('--ffprobe', default=shutil.which('ffprobe'))
    parser.add_argument('--verify-ffmpeg', default=shutil.which('ffmpeg'),
                        help='decodes MP4 audio outside the sandbox')
    args = parser.parse_args(argv)
    try:
        if sys.platform != 'darwin':
            raise CheckError('sandbox-exec needs macOS')
        if not args.ffprobe:
            raise CheckError('ffprobe is needed to verify the outputs (--ffprobe PATH)')
        with tempfile.TemporaryDirectory(prefix='koeta-offline-') as temporary:
            work = args.work
            if work is None:
                work = Path(temporary)
            else:
                work.mkdir(parents=True)
            report = run(args.app, work, args.ffprobe, args.ffmpeg, args.verify_ffmpeg or args.ffmpeg)
    except (CheckError, OSError, ValueError, KeyError, subprocess.TimeoutExpired, wave.Error) as error:
        print(f'offline check failed: {error}', file=sys.stderr)
        return 1
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0


if __name__ == '__main__':
    sys.exit(main())

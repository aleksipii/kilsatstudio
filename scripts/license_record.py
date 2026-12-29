#!/usr/bin/env python3
"""Check what ships against the licence record licenses/shipped-components.json.

Every shipped component needs a recorded revision, terms and notice. A check
fails on anything unrecorded; known missing notices must be listed as gaps.
A passing check is bookkeeping, not legal approval: distribution_approved stays
false and `check --distribution` fails while any gap or owner decision is open.

  python3 scripts/license_record.py check [--speech-bundle DIR] [--binary FILE]...
      [--exclude-embedded anton] [--distribution]
  python3 scripts/license_record.py prune SPEECH_BUNDLE NEW_DIRECTORY --exclude piper

Excluding the whole speech bundle needs no tool: package without --speech-bundle.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import shutil
import sys

RECORD = 'licenses/shipped-components.json'
DESCRIPTOR = 'speech-bundle.json'
SITE = 'python/lib/python3.12/site-packages'
# Repository files that package_macos.py ships, so a notice in them reaches users.
SHIPPED_NOTICES = ('LICENSE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt')
SUPPLIED = 'licenses/speech/'
LICENSE_NAME = re.compile(r'(?i)^(licen[cs]es?|copying|notice)([-._].*)?$')
# Parts of a pruned bundle. eSpeak NG stays: Kokoro needs its own copy.
EXCLUDABLE = {
    'piper': ('piper', 'bin', 'espeak/piper', f'{SITE}/piper', f'{SITE}/piper_tts-*.dist-info',
              f'{SITE}/piper_tts-*.data'),
    'ffmpeg': ('ffmpeg',),
}


def normalize(name):
    return re.sub(r'[-_.]+', '-', name).lower()


def supplied_files(repo):
    """Repository paths of the supplied licence texts, shipped as Resources/licenses/."""
    root = Path(repo) / SUPPLIED
    return sorted(p.relative_to(repo).as_posix() for p in root.rglob('*') if p.is_file())


def load(repo):
    path = Path(repo) / RECORD
    if not path.is_file():
        raise ValueError('missing licence record: ' + RECORD)
    record = json.loads(path.read_text(encoding='utf-8'))
    if record.get('schema_version') != 1 or record.get('distribution_approved') is not False:
        raise ValueError(RECORD + ': schema_version must be 1 and distribution_approved false')
    return record


def _text(path):
    """File contents, or '' when missing, unsafe or empty."""
    if path.is_symlink() or not path.is_file():
        return ''
    return path.read_text(encoding='utf-8', errors='replace').strip()


def _fields(label, entry, keys, errors):
    for key in keys:
        if not str(entry.get(key, '')).strip():
            errors.append(f'{label}: no recorded {key}')


def _repo_notice(repo, label, notice, errors):
    name = notice['file']
    if name not in SHIPPED_NOTICES and not name.startswith(SUPPLIED):
        errors.append(f'{label}: notice {name} is not shipped with the app')
    text = _text(repo / name)
    if not text:
        errors.append(f'{label}: missing notice {name}')
    elif notice.get('contains', '') not in text:
        errors.append(f'{label}: {name} lacks {notice["contains"][:60]!r}')


def check_repo(repo, record):
    """Checks that need only the checkout."""
    repo, errors, ids = Path(repo), [], set()
    for component in record.get('components', []):
        label = component.get('id', '?')
        if label in ids:
            errors.append(f'{label}: recorded twice')
        ids.add(label)
        _fields(label, component, ('id', 'revision', 'terms', 'source'), errors)
        if not component.get('notices'):
            errors.append(f'{label}: no recorded notice')
        for notice in component.get('notices', []):
            if 'file' in notice:
                _repo_notice(repo, label, notice, errors)
        for pin in component.get('pins', []):
            if pin['contains'] not in _text(repo / pin['file']):
                errors.append(f'{label}: revision differs from the pin in {pin["file"]}')
        embedded = component.get('embedded')
        if embedded:
            path = repo / embedded
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() not in component['revision']:
                errors.append(f'{label}: {embedded} differs from the recorded revision')
    for name, entry in record.get('python_distributions', {}).items():
        _fields('python:' + name, entry, ('version', 'terms'), errors)
        for file in entry.get('supplied', []):
            _repo_notice(repo, 'python:' + name, dict(file=file), errors)
    report = record.get('rust_report')
    if report:
        text = _text(repo / report)
        if not text:
            errors.append('missing Rust licence report ' + report)
        missing = text.partition('## Licence text still missing')[2]
        gaps = {gap['component'] for gap in record.get('gaps', [])}
        for crate in re.findall(r'^- (\S+ \S+) \(', missing, re.M):
            if 'rust:' + crate not in gaps:
                errors.append(f'rust:{crate}: no licence text and no recorded gap')
        review = text.partition('## Needs a human decision')[2].partition('## ')[0]
        for crate in re.findall(r'^\| (\S+ \d\S*) \|', review, re.M):
            errors.append(f'rust:{crate}: licence needs a human decision')
    return errors


def _file_pins(repo, documents):
    """{(file path suffix, sha256)} pinned anywhere inside the JSON documents."""
    pins = set()

    def walk(value):
        if isinstance(value, dict):
            if 'path' in value and 'sha256' in value:
                pins.add((value['path'], value['sha256']))
            value = list(value.values())
        if isinstance(value, list):
            for item in value:
                walk(item)

    for document in documents:
        walk(json.loads((repo / document).read_text(encoding='utf-8')))
    return pins


def _sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def _check_python(repo, record, bundle, errors):
    site = bundle / SITE
    if not site.is_dir():
        return
    recorded = record.get('python_distributions', {})
    owned = {'__pycache__', 'README.txt'}
    for info in sorted(site.glob('*.dist-info')):
        fields = dict(re.findall(r'^(Name|Version): (.+?)\s*$', _text(info / 'METADATA').partition('\n\n')[0], re.M))
        name = normalize(fields.get('Name', info.name))
        label = 'python:' + name
        entry = recorded.get(name)
        owned.add(info.name)
        owned.update(row[0].split('/')[0] for row in csv.reader(_text(info / 'RECORD').splitlines()) if row)
        if entry is None:
            errors.append(f'{label} {fields.get("Version")}: shipped but not recorded')
            continue
        if entry['version'] != fields.get('Version'):
            errors.append(f'{label}: ships {fields.get("Version")}, record says {entry["version"]}')
        in_wheel = any(path.is_file() and path.stat().st_size and (
            LICENSE_NAME.match(path.name) or path.relative_to(info).parts[0] == 'licenses')
            for path in info.rglob('*'))
        if not in_wheel and not entry.get('supplied'):
            errors.append(f'{label}: no licence text in the package or the record')
    for path in sorted(site.iterdir()):
        if path.name not in owned:
            errors.append(f'{SITE}/{path.name}: not owned by any recorded package')


def check_bundle(repo, record, bundle):
    """Every file in the speech bundle must belong to a recorded component."""
    repo, bundle, errors = Path(repo), Path(bundle), []
    descriptor = json.loads((bundle / DESCRIPTOR).read_text(encoding='utf-8'))
    files = [(p.relative_to(bundle).as_posix(), p) for p in sorted(bundle.rglob('*')) if not p.is_dir()]
    owners = [(prefix, component) for component in record['components'] for prefix in component.get('bundle', [])]
    present = {}
    for name, path in files:
        for prefix, component in owners:
            if name == prefix or (prefix.endswith('/') and name.startswith(prefix)):
                present.setdefault(component['id'], (component, []))[1].append((name, path))
                break
        else:
            errors.append(f'speech/{name}: shipped but not recorded')
    for label, (component, shipped) in present.items():
        for notice in component.get('notices', []):
            if 'bundle' in notice and not _text(bundle / notice['bundle']):
                errors.append(f'{label}: missing notice speech/{notice["bundle"]}')
        for key, expected in component.get('descriptor', {}).items():
            section, field = key.split('.')
            if descriptor.get(section, {}).get(field) != expected:
                errors.append(f'{label}: descriptor {key} differs from the recorded revision')
        if 'file_pins' in component:
            pins = _file_pins(repo, component['file_pins'])
            # The wrapper scripts in bin/ are generated by the build and are Koeta's own.
            for name, path in shipped:
                if name.startswith('bin/'):
                    continue
                relative, digest = name.partition('/')[2], _sha256(path)
                if (relative, digest) not in pins:
                    errors.append(f'{label}: speech/{name} is not the pinned revision')
    _check_python(repo, record, bundle, errors)
    return errors


def check_binaries(repo, record, binaries, excluded):
    """An excluded embedded asset must really be absent from the executables."""
    errors = []
    embedded = {c['id']: c['embedded'] for c in record['components'] if 'embedded' in c}
    for label in excluded:
        if label not in embedded:
            errors.append(f'{label}: not an excludable embedded asset ({", ".join(sorted(embedded))})')
            continue
        asset = (Path(repo) / embedded[label]).read_bytes()
        sample = asset[len(asset) // 2:][:256]
        for binary in binaries:
            data = binary if isinstance(binary, bytes) else Path(binary).read_bytes()
            if sample in data:
                errors.append(f'{label}: excluded, but a shipped executable still embeds it')
    return errors


def check(repo, speech_bundle=None, binaries=(), excluded=()):
    """Report dict; 'errors' is empty when everything shipped is recorded."""
    try:
        record = load(repo)
        errors = check_repo(repo, record)
        if speech_bundle is not None:
            errors += check_bundle(repo, record, speech_bundle)
        errors += check_binaries(repo, record, binaries, excluded)
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        record, errors = {}, [f'licence record check failed: {error}']
    return dict(distribution_approved=False, errors=sorted(set(errors)), excluded_embedded=sorted(excluded),
                gaps=record.get('gaps', []),
                open_items=[i for i in record.get('open_items', []) if i.get('status') != 'resolved'])


def prune(source, destination, exclude):
    """Copy a speech bundle without the excluded parts; the source is not touched."""
    source, destination = Path(source).resolve(), Path(destination).resolve()
    if destination.exists() or destination == source or source in destination.parents:
        raise ValueError('destination must be a new directory outside the source bundle')
    descriptor = json.loads((source / DESCRIPTOR).read_text(encoding='utf-8'))
    patterns = [pattern for part in exclude for pattern in EXCLUDABLE[part]]
    drop = {path for pattern in patterns for path in source.glob(pattern)}
    shutil.copytree(source, destination, symlinks=True,
                    ignore=lambda folder, names: [n for n in names if Path(folder) / n in drop])
    for part in exclude:
        descriptor.pop(part, None)
    descriptor['files'] = [f for f in descriptor.get('files', []) if f['path'].split('/')[0] not in exclude]
    descriptor['excluded'] = sorted(exclude)
    descriptor['bundle_id'] += ''.join(f'-without-{part}' for part in sorted(exclude))
    (destination / DESCRIPTOR).write_text(json.dumps(descriptor, indent=2, sort_keys=True) + '\n',
                                          encoding='utf-8')
    return destination


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest='command', required=True)
    checker = commands.add_parser('check')
    checker.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[1])
    checker.add_argument('--speech-bundle', type=Path)
    checker.add_argument('--binary', type=Path, action='append', default=[])
    checker.add_argument('--exclude-embedded', action='append', default=[])
    checker.add_argument('--distribution', action='store_true',
                         help='also fail while a notice gap or owner decision is open')
    pruner = commands.add_parser('prune')
    pruner.add_argument('source', type=Path)
    pruner.add_argument('destination', type=Path)
    pruner.add_argument('--exclude', action='append', choices=sorted(EXCLUDABLE), required=True)
    args = parser.parse_args(argv)
    if args.command == 'prune':
        try:
            print(prune(args.source, args.destination, args.exclude))
        except (OSError, ValueError, KeyError) as error:
            print(f'error: {error}', file=sys.stderr)
            return 2
        return 0
    report = check(args.repo, args.speech_bundle, args.binary, args.exclude_embedded)
    print(json.dumps(report, indent=2))
    if report['errors']:
        return 2
    return 1 if args.distribution and (report['gaps'] or report['open_items']) else 0


if __name__ == '__main__':
    sys.exit(main())

import importlib.util
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location('license_record', REPO / 'scripts/license_record.py')
record = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(record)


class RepositoryRecordTests(unittest.TestCase):
    """The committed record against this checkout."""

    def test_record_matches_the_checkout_and_stays_unapproved(self):
        report = record.check(REPO)
        self.assertEqual(report['errors'], [])
        self.assertFalse(report['distribution_approved'])
        self.assertEqual(len(report['open_items']), 7)
        self.assertEqual(record.main(['check']), 0)
        self.assertEqual(record.main(['check', '--distribution']), 1)

    def test_python_pins_are_the_recorded_versions(self):
        lines = (REPO / 'services/speech-bundle/constraints.txt').read_text().splitlines()
        pins = {record.normalize(name): version for name, version in
                (line.split('==') for line in lines if line and not line.startswith('#'))}
        recorded = {name: entry['version'] for name, entry in record.load(REPO)['python_distributions'].items()}
        # The English model is installed from a hash-pinned wheel, not from the constraints.
        self.assertEqual(pins, {k: v for k, v in recorded.items() if k != 'en-core-web-sm'})

    def test_cmudict_licence_is_in_the_shipped_notice_verbatim(self):
        text = (REPO / 'crates/motion-lipsync/data/CMUDICT-LICENSE').read_text().strip()
        self.assertIn(text, (REPO / 'NOTICE').read_text())


class FixtureTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.repo, self.bundle = self.root / 'repo', self.root / 'speech'
        model = b'model'
        self.write(self.repo / 'LICENSE', 'MIT')
        self.write(self.repo / 'font.ttf', 'F' * 2000)
        self.write(self.repo / 'pins.json', json.dumps(
            {'files': [{'path': 'voice.pt', 'sha256': hashlib.sha256(model).hexdigest()}]}))
        base = dict(revision='r1', terms='MIT', source='x', notices=[dict(file='LICENSE')])
        self.record = dict(
            schema_version=1, distribution_approved=False,
            components=[
                dict(base, id='glue', bundle=['speech-bundle.json']),
                dict(base, id='python', bundle=['python/']),
                dict(base, id='voices', bundle=['kokoro/'], file_pins=['pins.json']),
                dict(base, id='piper', bundle=['piper/', 'bin/']),
                dict(base, id='font', embedded='font.ttf',
                     revision=hashlib.sha256(b'F' * 2000).hexdigest()),
            ],
            python_distributions={'demo': dict(version='1.0', terms='MIT'),
                                  'piper-tts': dict(version='1.8.0', terms='GPL-3.0')},
            gaps=[], open_items=[])
        self.save()
        self.write(self.bundle / 'speech-bundle.json', json.dumps(dict(
            schema_version=1, bundle_id='b', piper={}, files=[{'path': 'piper/v.onnx'}])))
        self.write(self.bundle / 'kokoro/voice.pt', model)
        self.write(self.bundle / 'piper/v.onnx', 'voice')
        self.write(self.bundle / 'bin/piper', 'wrapper')
        self.distribution('demo', '1.0', 'demo')
        self.distribution('piper_tts', '1.8.0', 'piper')

    def write(self, path, content):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content if isinstance(content, bytes) else content.encode())

    def save(self):
        self.write(self.repo / record.RECORD, json.dumps(self.record))

    def distribution(self, name, version, module, licence=True):
        site = self.bundle / record.SITE
        info = f'{name}-{version}.dist-info'
        self.write(site / info / 'METADATA', f'Name: {name}\nVersion: {version}\n\nbody\n')
        self.write(site / info / 'RECORD', f'{module}/__init__.py,,\n')
        self.write(site / module / '__init__.py', 'x')
        if licence:
            self.write(site / info / 'LICENSE', 'text')

    def errors(self, **kwargs):
        return record.check(self.repo, self.bundle, **kwargs)['errors']

    def assert_error(self, fragment):
        errors = self.errors()
        self.assertTrue(any(fragment in e for e in errors), errors)

    def test_complete_bundle_passes(self):
        self.assertEqual(self.errors(), [])

    def test_missing_record_fails(self):
        (self.repo / record.RECORD).unlink()
        self.assert_error('missing licence record')

    def test_each_missing_field_or_notice_fails(self):
        for key in ('revision', 'terms', 'source'):
            with self.subTest(key):
                saved = self.record['components'][1][key]
                self.record['components'][1][key] = ''
                self.save()
                self.assert_error(f'python: no recorded {key}')
                self.record['components'][1][key] = saved
        self.record['components'][1]['notices'] = [dict(bundle='python/LICENSE.txt')]
        self.save()
        self.assert_error('missing notice speech/python/LICENSE.txt')
        self.record['components'][1]['notices'] = [dict(file='pins.json')]
        self.save()
        self.assert_error('is not shipped with the app')

    def test_unrecorded_file_package_version_and_licence_text_fail(self):
        self.write(self.bundle / 'extra/blob', 'x')
        self.write(self.bundle / record.SITE / 'stray.py', 'x')
        self.distribution('newdep', '2.0', 'newdep')
        for fragment in ('speech/extra/blob: shipped but not recorded', 'stray.py: not owned',
                         'python:newdep 2.0: shipped but not recorded'):
            self.assert_error(fragment)
        self.record['python_distributions']['newdep'] = dict(version='1.9', terms='MIT')
        self.save()
        self.assert_error('ships 2.0, record says 1.9')
        (self.bundle / record.SITE / 'newdep-2.0.dist-info/LICENSE').unlink()
        self.assert_error('python:newdep: no licence text')

    def test_changed_model_is_not_the_recorded_revision(self):
        self.write(self.bundle / 'kokoro/voice.pt', 'other')
        self.assert_error('speech/kokoro/voice.pt is not the pinned revision')

    def test_rust_crate_without_text_needs_a_recorded_gap(self):
        self.write(self.repo / 'report.md', '## Licence text still missing\n\n- block 0.1.6 (`MIT`, url)\n')
        self.record['rust_report'] = 'report.md'
        self.save()
        self.assert_error('rust:block 0.1.6: no licence text')
        self.record['gaps'] = [dict(component='rust:block 0.1.6', missing='notice', reason='r')]
        self.save()
        self.assertEqual(self.errors(), [])

    def test_excluded_asset_must_be_absent_from_executables(self):
        with_font, without = self.root / 'a', self.root / 'b'
        with_font.write_bytes(b'head' + b'F' * 2000)
        without.write_bytes(b'head')
        self.assertEqual(self.errors(binaries=[without], excluded=['font']), [])
        self.assertIn('still embeds it', self.errors(binaries=[with_font], excluded=['font'])[0])
        self.assertIn('not an excludable', self.errors(excluded=['nothing'])[0])

    def test_prune_removes_piper_and_leaves_the_source_alone(self):
        before = sorted(p.relative_to(self.bundle).as_posix() for p in self.bundle.rglob('*'))
        pruned = record.prune(self.bundle, self.root / 'pruned', ['piper'])
        for gone in ('piper', 'bin', record.SITE + '/piper', record.SITE + '/piper_tts-1.8.0.dist-info'):
            self.assertFalse((pruned / gone).exists(), gone)
        self.assertTrue((pruned / record.SITE / 'demo').is_dir())
        descriptor = json.loads((pruned / 'speech-bundle.json').read_text())
        self.assertNotIn('piper', descriptor)
        self.assertEqual((descriptor['files'], descriptor['excluded'], descriptor['bundle_id']),
                         ([], ['piper'], 'b-without-piper'))
        self.assertEqual(record.check(self.repo, pruned)['errors'], [])
        self.assertEqual(before, sorted(p.relative_to(self.bundle).as_posix() for p in self.bundle.rglob('*')))
        with self.assertRaises(ValueError):
            record.prune(self.bundle, self.bundle / 'inside', ['piper'])


if __name__ == '__main__':
    unittest.main()

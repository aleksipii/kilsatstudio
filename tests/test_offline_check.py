"""Offline check helpers; no app, model or inference required."""
import array
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('offline_check', ROOT / 'scripts/offline_check.py')
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


class OfflineCheckTests(unittest.TestCase):
    def test_profile_denies_network_and_allows_only_app_and_work(self):
        profile = check.sandbox_profile('/x/App.app', '/x/work', '/Users/someone')
        self.assertIn('(deny network*)', profile)
        self.assertIn('(deny file-write*)', profile)
        denied = profile.index('(deny file-read-data (subpath "/Users/someone") (subpath "/opt/homebrew")')
        self.assertLess(denied, profile.index('(allow file-read-data (subpath "/x/App.app") (subpath "/x/work"))'))

    def test_profile_rejects_paths_that_would_change_its_syntax(self):
        with self.assertRaises(check.CheckError):
            check.sandbox_profile('/x/a")(allow network*)("', '/w', '/h')

    def test_each_line_must_be_audible_in_its_own_interval(self):
        speech, silence = array.array('h', [3000, -3000] * 500), array.array('h', [0] * 1000)
        line = lambda start: {'actor': 'A', 'start_frame': start, 'duration_frames': 1000}
        manifest = {'sample_rate': 24000, 'dialogue': [line(0)]}
        self.assertEqual(check.line_levels(speech + silence, 24000, 1, manifest, 'x'), [3000])
        manifest['dialogue'].append(line(1000))
        with self.assertRaisesRegex(check.CheckError, 'silent'):
            check.line_levels(speech + silence, 24000, 1, manifest, 'x')
        with self.assertRaisesRegex(check.CheckError, 'no dialogue'):
            check.line_levels(speech, 24000, 1, {'sample_rate': 24000, 'dialogue': []}, 'x')

    def test_stories_cover_finnish_and_english(self):
        for (name, _), language in zip(check.LANGUAGES, ('fi', 'en')):
            self.assertIn(f'language: {language}\n', (check.STORIES / name).read_text(encoding='utf-8'))


class InstallConsentTests(unittest.TestCase):
    def test_speech_resources_are_not_downloaded_without_consent(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / 'speech'
            result = subprocess.run(
                [sys.executable, str(ROOT / 'scripts/build_speech_bundle.py'), '--output', str(output)],
                capture_output=True, timeout=60)
            self.assertEqual(result.returncode, 2)
            self.assertIn(b'--allow-downloads', result.stderr)
            self.assertFalse(output.exists())


if __name__ == '__main__':
    unittest.main()

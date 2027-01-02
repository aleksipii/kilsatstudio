import importlib.util
from pathlib import Path
import plistlib
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location('package_macos', Path(__file__).resolve().parents[1] / 'scripts/package_macos.py')
package = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(package)


class PackageTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.repo = self.root / 'source with spaces'
        for relative in ['LICENSE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt', 'examples/dialogue.yaml', 'examples/model.pt',
                         'services/kokoro-runtime/runtime.py',
                         'services/kokoro-runtime/doctor.py',
                         'services/kokoro-runtime/smoke_macos.py',
                         'services/kokoro-runtime/acceptance.py',
                         'services/kokoro-runtime/setup_kokoro.py',
                         'services/kokoro-runtime/setup-manifest.json',
                         'services/kokoro-runtime/requirements.txt',
                         'services/kokoro-runtime/README.md',
                         'services/kokoro-runtime/weights.pt', 'docs/practical-testing.md']:
            target = self.repo / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text('fixture')
        (self.repo / 'licenses').mkdir()
        (self.repo / 'licenses/shipped-components.json').write_text(
            '{"schema_version": 1, "distribution_approved": false, "components": []}')
        self.binary = self.root / 'studio-desktop'
        self.binary.write_text('executable fixture')
        self.binary.chmod(0o755)
        self.bundle = self.root / package.APP_NAME

    def stage(self):
        return package.stage_bundle(self.repo, self.binary, self.bundle, 'abc123', 'arm64', 'debug')

    def test_layout_permissions_and_allowlisted_resources(self):
        self.stage()
        contents = self.bundle / 'Contents'
        with (contents / 'Info.plist').open('rb') as handle:
            self.assertEqual(plistlib.load(handle)['CFBundleExecutable'], 'studio-desktop')
        self.assertTrue((contents / 'MacOS/studio-desktop').stat().st_mode & 0o111)
        resources = contents / 'Resources'
        self.assertTrue((resources / 'examples/dialogue.yaml').is_file())
        self.assertTrue((resources / 'services/kokoro-runtime/runtime.py').is_file())
        for helper in ['doctor.py', 'smoke_macos.py', 'acceptance.py', 'setup_kokoro.py', 'setup-manifest.json']:
            self.assertEqual((resources / 'services/kokoro-runtime' / helper).read_text(), 'fixture')
        self.assertEqual(list(resources.rglob('*.pt')), [])
        self.assertIn('abc123', (resources / 'BUILD-INFO.txt').read_text())

    def test_universal_bundle_records_arch_and_keeps_macos_13_floor(self):
        package.stage_bundle(self.repo, self.binary, self.bundle, 'abc123', 'universal', 'release')
        contents = self.bundle / 'Contents'
        self.assertIn('Architecture: universal', (contents / 'Resources/BUILD-INFO.txt').read_text())
        with (contents / 'Info.plist').open('rb') as handle:
            self.assertEqual(plistlib.load(handle)['LSMinimumSystemVersion'], '13.0')

    def test_source_license_preserved_in_bundle_and_distribution(self):
        source = self.repo / 'LICENSE'
        source.write_bytes(b'source license fixture\r\nCopyright fixture\r\n')
        distribution = self.root / 'distribution'
        bundle = package.stage_distribution(self.repo, self.binary, distribution,
                                            'abc123', 'arm64', 'debug')
        self.assertEqual((distribution / 'LICENSE').read_bytes(), source.read_bytes())
        self.assertEqual((bundle / 'Contents/Resources/LICENSE').read_bytes(), source.read_bytes())
        self.assertEqual({path.name for path in distribution.iterdir()}, {package.APP_NAME, 'LICENSE'})

    def test_requires_regular_nonempty_source_license_before_writing(self):
        source = self.repo / 'LICENSE'
        source.unlink()
        for invalid_kind in ('missing', 'empty', 'directory', 'symlink'):
            with self.subTest(invalid_kind=invalid_kind):
                if invalid_kind == 'empty':
                    source.touch()
                elif invalid_kind == 'directory':
                    source.mkdir()
                elif invalid_kind == 'symlink':
                    source.symlink_to(self.binary)
                with self.assertRaisesRegex(ValueError, 'LICENSE.*repository source license'):
                    self.stage()
                self.assertFalse(self.bundle.exists())
                if source.is_dir():
                    source.rmdir()
                elif source.exists():
                    source.unlink()

    def test_archive_command_contains_app_and_adjacent_license(self):
        output = self.root / 'preview.zip'
        commands = []

        def run(command, check):
            self.assertTrue(check)
            commands.append(command)
            if command[0] == 'ditto':
                self.assertNotIn('--keepParent', command)
                staging = Path(command[-2])
                self.assertEqual(command[-1], str(output))
                self.assertEqual((staging / 'LICENSE').read_bytes(), (self.repo / 'LICENSE').read_bytes())
                self.assertTrue((staging / package.APP_NAME / 'Contents/MacOS/studio-desktop').is_file())

        arguments = ['package_macos.py', '--repo', str(self.repo), '--binary', str(self.binary),
                     '--output', str(output), '--commit', 'abc123', '--arch', 'arm64']
        with patch.object(package.sys, 'platform', 'darwin'), \
                patch.object(package.sys, 'argv', arguments), \
                patch.object(package.subprocess, 'run', side_effect=run), \
                patch('builtins.print'):
            package.main()
        self.assertEqual([command[0] for command in commands], ['codesign', 'codesign', 'ditto'])

    def test_packaging_refuses_without_a_licence_record(self):
        (self.repo / 'licenses/shipped-components.json').unlink()
        arguments = ['package_macos.py', '--repo', str(self.repo), '--binary', str(self.binary),
                     '--output', str(self.root / 'preview.zip'), '--commit', 'abc123', '--arch', 'arm64']
        with patch.object(package.sys, 'platform', 'darwin'), \
                patch.object(package.sys, 'argv', arguments), \
                patch.object(package.subprocess, 'run') as run, \
                patch.object(package.sys, 'stderr'):
            with self.assertRaises(SystemExit):
                package.main()
        run.assert_not_called()
        self.assertFalse((self.root / 'preview.zip').exists())

    def test_optional_gpu_helper_and_legacy_absence(self):
        self.stage()
        self.assertFalse((self.bundle / 'Contents/Resources/bin/gpu_probe').exists())
        import shutil
        shutil.rmtree(self.bundle)
        package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64', 'debug', self.binary)
        helper = self.bundle / 'Contents/Resources/bin/gpu_probe'
        self.assertEqual(helper.read_bytes(), self.binary.read_bytes())
        self.assertTrue(helper.stat().st_mode & 0o111)

    def test_invalid_optional_helper_is_rejected_before_writing(self):
        for helper in (self.root / 'absent', self.repo / 'examples/dialogue.yaml'):
            with self.assertRaisesRegex(ValueError, 'gpu probe'):
                package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64', 'debug', helper)
            self.assertFalse(self.bundle.exists())
        link = self.root / 'linked-helper'
        link.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'gpu probe'):
            package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64', 'debug', link)

    def test_generated_icon_has_valid_png_payload(self):
        self.stage()
        icon = (self.bundle / 'Contents/Resources/KoetaStudio.icns').read_bytes()
        self.assertEqual(icon[:4], b'icns')
        self.assertEqual(int.from_bytes(icon[4:8], 'big'), len(icon))
        self.assertEqual(icon[8:12], b'ic09')
        self.assertEqual(int.from_bytes(icon[12:16], 'big'), len(icon) - 8)
        import struct
        import zlib
        png = icon[16:]
        self.assertEqual(png[:8], b'\x89PNG\r\n\x1a\n')
        offset, compressed = 8, bytearray()
        while offset < len(png):
            length = int.from_bytes(png[offset:offset + 4], 'big')
            kind = png[offset + 4:offset + 8]
            payload = png[offset + 8:offset + 8 + length]
            crc = int.from_bytes(png[offset + 8 + length:offset + 12 + length], 'big')
            self.assertEqual(crc, zlib.crc32(kind + payload) & 0xffffffff)
            if kind == b'IHDR':
                self.assertEqual(struct.unpack('>IIBBBBB', payload), (512, 512, 8, 6, 0, 0, 0))
            if kind == b'IDAT':
                compressed.extend(payload)
            offset += length + 12
        self.assertEqual(offset, len(png))
        self.assertEqual(len(zlib.decompress(compressed)), 512 * (1 + 512 * 4))
        self.assertEqual(icon, package.app_icon())

    def test_document_types_are_editor_alternatives(self):
        self.stage()
        with (self.bundle / 'Contents/Info.plist').open('rb') as handle:
            info = plistlib.load(handle)
        self.assertTrue((self.bundle / 'Contents/Resources' / info['CFBundleIconFile']).is_file())
        project, yaml = info['CFBundleDocumentTypes']
        for document in (project, yaml):
            self.assertEqual(document['CFBundleTypeRole'], 'Editor')
            self.assertEqual(document['LSHandlerRank'], 'Alternate')
        declaration, = info['UTExportedTypeDeclarations']
        self.assertEqual(project['LSItemContentTypes'], [declaration['UTTypeIdentifier']])
        self.assertEqual(declaration['UTTypeConformsTo'], ['public.json'])
        self.assertEqual(declaration['UTTypeTagSpecification']['public.filename-extension'], ['kilsat'])
        self.assertEqual(yaml['CFBundleTypeExtensions'], ['yaml', 'yml'])

    def test_refuses_existing_bundle(self):
        self.stage()
        with self.assertRaisesRegex(ValueError, 'already exists'):
            self.stage()

    def test_requires_diagnostic_helpers_before_writing(self):
        for helper in ['doctor.py', 'smoke_macos.py', 'acceptance.py', 'setup_kokoro.py', 'setup-manifest.json']:
            path = self.repo / 'services/kokoro-runtime' / helper
            path.unlink()
            with self.assertRaisesRegex(ValueError, helper):
                self.stage()
            self.assertFalse(self.bundle.exists())
            path.write_text('fixture')

    def test_requires_executable(self):
        self.binary.chmod(0o644)
        with self.assertRaisesRegex(ValueError, 'executable'):
            self.stage()

    def test_requires_all_resources_before_writing(self):
        (self.repo / 'docs/practical-testing.md').unlink()
        with self.assertRaisesRegex(ValueError, 'missing or unsafe'):
            self.stage()
        self.assertFalse(self.bundle.exists())

    def test_rejects_symlinked_resource(self):
        path = self.repo / 'services/kokoro-runtime/runtime.py'
        path.unlink()
        path.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'unsafe'):
            self.stage()

    def test_head_helper_is_explicit_executable_and_camera_usage_declared(self):
        package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64',
                             'debug', self.binary, self.binary)
        helper = self.bundle / 'Contents/Resources/bin/head_pose'
        self.assertEqual(helper.read_bytes(), self.binary.read_bytes())
        self.assertTrue(helper.stat().st_mode & 0o111)
        with (self.bundle / 'Contents/Info.plist').open('rb') as handle:
            description = plistlib.load(handle)['NSCameraUsageDescription']
        self.assertIn('pään kallistuksen paikalliseen seurantaan', description)
        self.assertIn('liikkeen tallentamiseen animaatioksi', description)
        self.assertIn('Kuvia tai ääntä ei tallenneta eikä lähetetä.', description)
        embedded_plist = Path(__file__).resolve().parents[1] / 'services/head-pose/Info.plist'
        with embedded_plist.open('rb') as handle:
            self.assertEqual(description, plistlib.load(handle)['NSCameraUsageDescription'])

    def test_microphone_usage_is_declared(self):
        package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64', 'debug')
        with (self.bundle / 'Contents/Info.plist').open('rb') as handle:
            description = plistlib.load(handle)['NSMicrophoneUsageDescription']
        self.assertIn('vain, kun äänität repliikin', description)

    def test_rejects_symlinked_head_helper_before_staging(self):
        link = self.root / 'head-helper-link'
        link.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'head pose helper'):
            package.stage_bundle(self.repo, self.binary, self.bundle, 'abc', 'arm64',
                                 'debug', head_pose=link)
        self.assertFalse(self.bundle.exists())


if __name__ == '__main__':
    unittest.main()

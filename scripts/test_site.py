"""Run with python3 scripts/test_site.py. Uses synthetic ZIPs in a temporary directory."""

import hashlib
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

import build_site as website


class SiteTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "site").symlink_to(website.ROOT / "site", target_is_directory=True)
        self.addCleanup(setattr, website, "ROOT", website.ROOT)
        website.ROOT = self.root
        self.page = self.root / "dist/site/index.html"
        sums = []
        for target in website.TARGETS:
            path = self.root / f"stilltime-{target}.zip"
            with ZipFile(path, "w") as package:
                name = "StillTime.exe" if target.startswith("windows") else "StillTime.app/Contents/MacOS/StillTime"
                package.writestr(name, b"test fixture")
            sums.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
        (self.root / "SHA256SUMS").write_text("\n".join(sums))

    def test_local_and_public(self):
        website.build(self.root, "v0.1.0-preview")
        self.assertEqual(len(list((self.page.parent / "downloads").glob("*.zip"))), 3)
        self.assertIn('href="downloads/SHA256SUMS"', self.page.read_text())
        website.build(self.root, "v0.1.0", "jordcodes/stilltime")
        self.assertFalse((self.page.parent / "downloads").exists())
        self.assertEqual(self.page.read_text().count("releases/download/v0.1.0/"), 4)
        self.assertNotIn("Public downloads for", self.page.read_text())
        for asset in ("style.css", "site.js"):
            version = hashlib.sha256((self.root / "site" / asset).read_bytes()).hexdigest()[:12]
            self.assertIn(f'"{asset}?v={version}"', self.page.read_text())

    def test_bad_packages_stop_build(self):
        path = self.root / "stilltime-windows-x64.zip"
        path.write_bytes(b"wrong")
        with self.assertRaisesRegex(ValueError, "Checksum"):
            website.build(self.root, "v0.1.0")
        path.unlink()
        with self.assertRaises(FileNotFoundError):
            website.build(self.root, "v0.1.0")
        self.assertFalse(self.page.exists())

    def test_reject_invalid_release(self):
        with self.assertRaises(ValueError):
            website.build(self.root, '../other"')
        with self.assertRaises(ValueError):
            website.build(self.root, "v0.1.0", "invalid/repo/path")


if __name__ == "__main__":
    unittest.main()

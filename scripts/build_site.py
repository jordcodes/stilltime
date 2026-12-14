"""Stage a static download page from a complete, checksum-verified release."""

import argparse
import hashlib
import re
import shutil
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
TARGETS = {
    "windows-x64": "Windows · x64",
    "macos-arm64": "Mac · Apple Silicon",
    "macos-x64": "Mac · Intel",
}


def build(directory, tag, repository=None):
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?", tag):
        raise ValueError("Expected a version such as v0.1.0")
    if repository and not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
        raise ValueError("Expected a GitHub owner/repository")
    output = ROOT / "dist/site"
    source = ROOT / "site"
    html = (source / "index.html").read_text(encoding="utf8")
    base = f"https://github.com/{repository}/releases/download/{tag}" if repository else "downloads"
    sums = (directory / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    links = [f"<p>Version {tag[1:]} · ZIP downloads</p>"]
    files = ["SHA256SUMS"]
    for key, label in TARGETS.items():
        name = f"stilltime-{key}.zip"
        path = directory / name
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if sums.count(f"{digest}  {name}") != 1:
            raise ValueError(f"Checksum missing or incorrect for {name}")
        with ZipFile(path) as archive:
            executable = "StillTime.exe" if key.startswith("windows") else "StillTime.app/Contents/MacOS/StillTime"
            if not any(n == executable or n.endswith("/" + executable) for n in archive.namelist()):
                raise ValueError(f"Missing executable in {name}")
            if archive.testzip():
                raise ValueError(f"Corrupt archive {name}")
        files.append(name)
        mb = path.stat().st_size / 1_000_000
        links.append(f'<a class="package" id="{key}" href="{base}/{name}" download>'
                     f'{label}<span>{mb:.1f} MB ↓</span></a>')
    links.append(f'<a class="checksums" href="{base}/SHA256SUMS">SHA-256 checksums</a>')
    before, after = html.split("<!-- packages -->")
    html = before + "\n".join(links) + after.split("<!-- /packages -->")[1]
    if repository:
        # Refresh cached styles and platform labels whenever their content changes.
        for asset in ("style.css", "site.js"):
            version = hashlib.sha256((source / asset).read_bytes()).hexdigest()[:12]
            html = html.replace(f'"{asset}"', f'"{asset}?v={version}"')
        html = html.replace("<!-- source -->", f'<a href="https://github.com/{repository}">Source on GitHub</a>')
    if output.exists():
        shutil.rmtree(output)
    shutil.copytree(source, output)
    if not repository:
        (output / "downloads").mkdir()
        for name in files:
            shutil.copyfile(directory / name, output / "downloads" / name)
    (output / "index.html").write_text(html, encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    parser.add_argument("--public-repository", help="Link to public release files instead of copying ZIPs")
    args = parser.parse_args()
    build(args.directory, args.tag, args.public_repository)

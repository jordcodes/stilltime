# Download website

Open `site/index.html` directly for the pre-release page. All fonts, screenshots, styles and scripts are local. The timer demonstration runs only when started. It uses a monotonic deadline and stops after five seconds of overtime. No visitor information leaves the page for platform detection.

## Test downloads locally

Use the three ZIPs from a single trusted native build and their matching SHA-256 files. For example, from the project root, using a fresh directory and the ID of a successful run:

```sh
mkdir -p target/site-packages
gh run download RUN_ID --pattern 'stilltime-*' --dir target/site-packages
cd target/site-packages
cat stilltime-*/*.zip.sha256 | tr -d '\r' > SHA256SUMS
cp stilltime-*/*.zip .
cd ../..
python3 scripts/build_site.py target/site-packages v0.1.0-preview
```

Open `dist/site/index.html`. Check all three downloads, compare file sizes, open setup help by keyboard and try Start, Pause, Resume, overtime, Replay and Reset. The local version copies ZIPs and checksums under `downloads/`. Keep private builds local. Generating the site replaces only `dist/site/`.

## Publish when authorised

The default project address is https://jordcodes.github.io/stilltime/ once Pages is enabled and deployed. No custom domain is required. This workflow expects public GitHub release assets. A private repository with restricted downloads cannot serve those links to anonymous visitors.

1. Confirm approval for public distribution, branding, licence notices, signing status and hardware testing. Verify the source and tagged release are publicly accessible before proceeding.
2. In repository Settings → Pages, choose GitHub Actions as the source.
3. In Actions → Publish download site, run the workflow from main with the existing release tag, for example `v0.1.0`. It downloads all three files without credentials, checks SHA-256 and ZIP contents and deploys the static site. Downloads point to that exact release. A missing file or invalid checksum stops deployment.
4. Verify the live page in a signed-out browser. Repeat the manual deployment for each release. A normal push or tag never deploys this website.

The Manrope Latin variable font is distributed under the SIL Open Font License in the site assets. The screenshots show the native application with local sample data.

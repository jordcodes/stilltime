$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --locked --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw "Release compilation failed" }
$folder = "dist/windows"
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -Force -ItemType Directory $folder | Out-Null
Copy-Item target/x86_64-pc-windows-msvc/release/stilltime.exe "$folder/StillTime.exe"
Copy-Item README.md,LICENSE,CONTRIBUTING.md $folder
Copy-Item -Recurse -Force docs "$folder/"
Copy-Item -Recurse -Force notices "$folder/"
cargo bundle-licenses --format json --output "$folder/THIRD-PARTY.json"
if ($LASTEXITCODE) { throw "Notice generation failed" }
$zip = "stilltime-windows-x64.zip"
Compress-Archive -Force -Path "$folder/StillTime.exe","$folder/LICENSE","$folder/README.md","$folder/THIRD-PARTY.json","$folder/notices","$folder/docs","$folder/CONTRIBUTING.md" -DestinationPath "dist/$zip"
$hash = (Get-FileHash "dist/$zip" -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $zip" | Set-Content -Encoding ascii "dist/$zip.sha256"

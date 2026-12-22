# Build rilis lalu salin hasilnya ke folder dist/
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --release -p aftertone
if ($LASTEXITCODE -ne 0) { exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target/release/aftertone.dll dist/Aftertone.vst3 -Force
Copy-Item target/release/aftertone.dll dist/Aftertone.clap -Force
Write-Host "Selesai. Salin dist\Aftertone.vst3 ke C:\Program Files\Common Files\VST3\"

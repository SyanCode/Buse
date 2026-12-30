# Builds the Windows installer, with the two programs that link Claude and the browser.
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true

$root = Split-Path $PSScriptRoot
$desktop = Join-Path $root "apps/desktop"
$helpers = Join-Path $desktop "src-tauri/helpers"

Push-Location $root
cargo build --release --locked -p buse-mcp
New-Item -ItemType Directory -Force $helpers | Out-Null
foreach ($name in "buse-mcp", "buse-browser") {
    # Tauri wants the name of the system in the file name.
    Copy-Item "target/release/$name.exe" "$helpers/$name-x86_64-pc-windows-msvc.exe"
}
Set-Location $desktop
npx tauri build --config src-tauri/tauri.helpers.conf.json
Pop-Location

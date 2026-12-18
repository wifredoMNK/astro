# Hace los dos instaladores de Windows (ARM64 y x64) y los deja en la carpeta «instaladores».
# Quita la carpeta del usuario de dentro del programa, para que no aparezca su nombre.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
# fuera los instaladores de versiones anteriores
Remove-Item src-tauri\target\release\bundle\nsis\*.exe, src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\*.exe -ErrorAction SilentlyContinue
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
npx tauri build --bundles nsis
if ($LASTEXITCODE) { exit 1 }
cargo build -p ort-sys --release --target x86_64-pc-windows-msvc --manifest-path src-tauri/Cargo.toml
npx tauri build --bundles nsis --target x86_64-pc-windows-msvc --config src-tauri/tauri.x64.conf.json
if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force instaladores | Out-Null
Remove-Item instaladores\*.exe -ErrorAction SilentlyContinue
Copy-Item src-tauri\target\release\bundle\nsis\*-setup.exe instaladores\
Copy-Item src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\*-setup.exe instaladores\
Get-ChildItem instaladores

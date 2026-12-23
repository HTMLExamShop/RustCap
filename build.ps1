$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$vcpkg = Get-Command vcpkg.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
if (!$vcpkg) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $install = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $vcpkg = Join-Path $install 'VC\vcpkg\vcpkg.exe'
}
& $vcpkg install --triplet x64-rustcap --overlay-triplets=triplets --x-install-root=target/static
if ($LASTEXITCODE) { throw 'vcpkg failed' }
python -B tools/license_check.py
if ($LASTEXITCODE) { throw 'License or inventory check failed' }
cargo test --locked --release
if ($LASTEXITCODE) { throw 'Tests failed' }
cargo build --locked --release
if ($LASTEXITCODE) { throw 'Build failed' }
Get-Item target\release\RustCap.exe

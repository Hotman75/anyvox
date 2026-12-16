#Requires -Version 7
# Downloads VB-Audio's package from its official site, for the installers that
# include it (`tauri build --config src-tauri/installer/vb-cable.conf.json`).
# Fails unless it is exactly the package of installer/vb-cable.json: a new one
# is adopted by hand, once checked. The package is never in the repository.
$ErrorActionPreference = 'Stop'

$installer = Join-Path $PSScriptRoot '../../apps/desktop/src-tauri/installer'
$pinned = Get-Content (Join-Path $installer 'vb-cable.json') -Raw | ConvertFrom-Json
$folder = New-Item -ItemType Directory -Force (Join-Path $installer 'vb-cable')
$package = Join-Path $folder $pinned.file

$download = "$package.part"
Invoke-WebRequest $pinned.url -OutFile $download -MaximumRetryCount 3 -RetryIntervalSec 5
$sha256 = (Get-FileHash $download -Algorithm SHA256).Hash
if ($sha256 -ne $pinned.sha256) {
    Remove-Item $download
    throw "Not the expected VB-CABLE package: its SHA-256 is $sha256."
}
Move-Item $download $package -Force
"VB-CABLE package checked: $($pinned.file)"

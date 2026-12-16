#Requires -Version 7
# Gathers what a release publishes: the installer, its update signature, the
# update manifest (latest.json) and the SHA-256 sums.
param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$BundleDir,
    [Parameter(Mandatory)][string]$OutputDir,
    [string]$Repository = 'Hotman75/anyvox'
)
$ErrorActionPreference = 'Stop'

$name = "Anyvox_${Version}_x64-setup.exe"
$installer = Join-Path $BundleDir $name
foreach ($file in $installer, "$installer.sig") {
    if (-not (Test-Path $file)) { throw "Missing file: $file" }
}
New-Item -ItemType Directory $OutputDir | Out-Null
Copy-Item $installer, "$installer.sig" $OutputDir

[ordered]@{
    version   = $Version
    pub_date  = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = [ordered]@{
            signature = (Get-Content "$installer.sig" -Raw).Trim()
            url       = "https://github.com/$Repository/releases/download/v$Version/$name"
        }
    }
} | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $OutputDir 'latest.json')

$hash = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLower()
"$hash  $name`n" | Set-Content -NoNewline (Join-Path $OutputDir 'SHA256SUMS.txt')
"SHA-256 of ``$name``: ``$hash``"

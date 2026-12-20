#Requires -Version 7
# Makes the site serve a published release: downloads its installer from GitHub,
# checks it against SHA256SUMS.txt, then writes site/release.json.
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Repository = 'Hotman75/anyvox'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$tag = "v$Version"
$name = "Anyvox_${Version}_x64-setup.exe"
$release = gh release view $tag --repo $Repository --json isDraft,isPrerelease,publishedAt | ConvertFrom-Json
if ($release.isDraft) { throw "$tag is still a draft" }

$folder = Join-Path ([IO.Path]::GetTempPath()) "anyvox-site-$([guid]::NewGuid())"
New-Item -ItemType Directory $folder | Out-Null
try {
    gh release download $tag --repo $Repository --dir $folder --pattern $name --pattern SHA256SUMS.txt
    $installer = Get-Item (Join-Path $folder $name)
    $hash = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLower()
    if ((Get-Content (Join-Path $folder 'SHA256SUMS.txt')) -notcontains "$hash  $name") {
        throw "${name}: its SHA-256 is not the one of SHA256SUMS.txt"
    }
    [ordered]@{
        version = $Version
        channel = $release.isPrerelease ? 'trial' : 'stable'
        file    = $name
        sha256  = $hash
        size    = $installer.Length
        date    = $release.publishedAt.ToString('yyyy-MM-dd')
    } | ConvertTo-Json | Set-Content (Join-Path $PSScriptRoot '../../site/release.json')
}
finally {
    Remove-Item -Recurse -Force $folder
}
"site/release.json: $name, $hash"

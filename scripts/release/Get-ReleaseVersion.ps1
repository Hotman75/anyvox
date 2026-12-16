#Requires -Version 7
# Prints the version of the app, read from Cargo.toml. With a tag, fails unless
# the tag is exactly that version.
param([string]$Tag)
$ErrorActionPreference = 'Stop'

$metadata = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed.' }
$version = ($metadata.packages | Where-Object name -EQ 'anyvox-desktop').version
if (-not $version) { throw 'anyvox-desktop was not found in the workspace.' }
if ($Tag -and $Tag -cne "v$version") {
    throw "The tag is $Tag but the version in Cargo.toml is $version."
}
$version

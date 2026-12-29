#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName = 'Validate')]
param(
    [Parameter(Mandatory)][ValidateSet('1', '2')][string] $Major,
    [Parameter(Mandatory, ParameterSetName = 'Release')][string] $AssetDirectory,
    [Parameter(ParameterSetName = 'Release')][ValidateNotNullOrEmpty()][string] $InstallerDirectory,
    [Parameter(Mandatory, ParameterSetName = 'Release')][scriptblock] $GitHub
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_REF -cnotmatch '\Arefs/tags/v([12]\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))\z') {
    throw 'Expected a stable v1.x.y or v2.x.y tag.'
}
$version = $Matches[1]
if (!$version.StartsWith("$Major.") -or $env:GITHUB_REF_NAME -cne "v$version") {
    throw 'Tag does not match the release workflow or ref name.'
}

function Assert-ReleaseNotes {
    $file = Get-Item -LiteralPath "docs/releases/$version.md" -Force -ErrorAction SilentlyContinue
    if ($file -isnot [IO.FileInfo] -or $file.LinkType -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $file.Name -cne "$version.md" -or
        [IO.File]::ReadAllText($file.FullName) -cnotmatch "\A# Java Version Manager $([regex]::Escape($version)) · Windows x64\r?\n\s*\S") {
        throw 'Missing or invalid release notes.'
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Release') {
    $PSNativeCommandUseErrorActionPreference = $true
    $tag = $env:GITHUB_REF_NAME
    $repo = $env:GITHUB_REPOSITORY
    if ($Major -eq '2') {
        Assert-ReleaseNotes
        & "$PSScriptRoot/check-build-hashes.ps1" -Directory $AssetDirectory -Version $version `
            -WindowsHash $env:JVM_WINDOWS_SHA256 -SourceHash $env:JVM_SOURCE_SHA256
        $prefix = "Java-Version-Manager-$version"
        $archives = @("$prefix-windows-x64.zip", "$prefix-source.zip")
        $options = @('--draft', '--latest=false', '--notes-file', "docs/releases/$version.md",
                     '--title', "Java Version Manager $version")
    } else {
        & "$PSScriptRoot/check-build-hashes.ps1" -Directory $AssetDirectory -Version $version -LegacyHash $env:JVM_LEGACY_SHA256
        $archives = @('java-manager.zip')
        $options = @('--latest', '--title', "Release $tag", '--notes', "PowerShell $tag")
    }
    & "$PSScriptRoot/check-bundle.ps1" -Directory $AssetDirectory -Version $version
    $assets = foreach ($name in $archives) {
        $path = (Get-Item -LiteralPath (Join-Path $AssetDirectory $name)).FullName
        $path
        "$path.sha256"
    }
    if ($InstallerDirectory) {
        if ($Major -ne '2') { throw 'Setup is only available for 2.x' }
        & "$PSScriptRoot/check-installer.ps1" -Directory $InstallerDirectory -Version $version -SetupHash $env:JVM_SETUP_SHA256
        $setup = (Get-Item -LiteralPath (Join-Path $InstallerDirectory "$prefix-setup-x64.exe")).FullName
        $assets += @($setup, "$setup.sha256")
    }
    $existing = & $GitHub api --paginate "repos/$repo/releases" --jq '.[].tag_name'
    if ($tag -cin $existing) { throw "Release or draft already exists for $tag" }
    $commit = & $GitHub api "repos/$repo/commits/$env:GITHUB_REF" --jq '.sha'
    if (!$commit -or $commit -cne $env:GITHUB_SHA) { throw 'Tag moved after the workflow started.' }
    & $GitHub release create $tag --repo $repo --verify-tag @options @assets
    return
}

if ($Major -eq '1') {
    $legacy = Get-Content -LiteralPath version.json -Raw | ConvertFrom-Json
    if ($legacy.latestVersion -cne $version) { throw 'Tag differs from version.json.' }
} else {
    $meta = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or !$meta.workspace_members) { throw 'Cannot read workspace versions.' }
    foreach ($id in $meta.workspace_members) {
        $member = $meta.packages | Where-Object id -CEQ $id
        if ($member.version -cne $version) { throw "Tag differs from $id." }
    }
    Assert-ReleaseNotes
}
"Validated $env:GITHUB_REF"

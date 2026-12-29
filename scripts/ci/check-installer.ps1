#requires -Version 7.4
using namespace System.IO
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Directory,
    [Parameter(Mandatory)][ValidatePattern('\A2\.\d+\.\d+(?:-rc\.[1-9]\d*)?\z')][string] $Version,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string] $SetupHash
)

$ErrorActionPreference = 'Stop'
$dir = Get-Item -LiteralPath $Directory -Force
if ($dir -isnot [DirectoryInfo] -or ($dir.Attributes -band [FileAttributes]::ReparsePoint)) {
    throw 'Expected an ordinary installer directory'
}
$name = "Java-Version-Manager-$Version-setup-x64.exe"
$files = @(Get-ChildItem -LiteralPath $dir.FullName -Force)
if ($files.Count -ne 2 -or $files.Name -cnotcontains $name -or $files.Name -cnotcontains "$name.sha256") {
    throw 'Expected only the installer and its checksum'
}
foreach ($file in $files) {
    if ($file -isnot [FileInfo] -or $file.LinkType -or ($file.Attributes -band [FileAttributes]::ReparsePoint)) {
        throw "Unexpected installer path $file"
    }
}
$setup = Join-Path $dir.FullName $name
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
if ($hash -ne $SetupHash) { throw 'Installer build SHA-256 mismatch' }
$record = "$hash  $name`n"
if ([FileInfo]::new("$setup.sha256").Length -ne $record.Length -or
    [Text.Encoding]::ASCII.GetString([File]::ReadAllBytes("$setup.sha256")) -cne $record) {
    throw 'Installer checksum mismatch'
}
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($setup)
if ($info.ProductName.TrimEnd(' ') -cne 'Java Version Manager' -or $info.CompanyName.TrimEnd(' ') -cne 'Articuno' -or
    $info.ProductVersion.TrimEnd(' ') -cne $Version -or $info.FileDescription.TrimEnd(' ') -cne 'Java Version Manager Setup') {
    throw 'Wrong installer metadata'
}
"PASS $name $hash"

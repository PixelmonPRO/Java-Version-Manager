#requires -Version 7.4
using namespace System.IO
using namespace System.IO.Compression
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BundleDirectory,
    [Parameter(Mandatory)][string] $Iscc,
    [ValidatePattern('\A[0-9a-fA-F]{40}\z')][string] $CertificateThumbprint
)

$ErrorActionPreference = 'Stop'
$signing = @{}
$compilerOptions = @()
if ($PSBoundParameters.ContainsKey('CertificateThumbprint')) {
    $signing.CertificateThumbprint = $CertificateThumbprint
    $compilerOptions = @(& "$PSScriptRoot/authenticode.ps1" -CheckCertificate -InnoSetup @signing)
}
$zip = @(Get-ChildItem -LiteralPath $BundleDirectory -File -Filter '*-windows-x64.zip')
if ($zip.Count -ne 1 -or $zip[0].Name -cnotmatch '\AJava-Version-Manager-(2\.\d+\.\d+(?:-rc\.\d+)?)-windows-x64\.zip\z') { throw 'Expected one Windows archive.' }
$version = $Matches[1]
$fileVersion = ($version -split '-')[0] + '.0'
& "$PSScriptRoot/../../scripts/ci/check-bundle.ps1" -Directory $BundleDirectory -Version $version
$work = [Directory]::CreateTempSubdirectory('jvm-setup-').FullName
$product = 'JVM.Test.' + [guid]::NewGuid().ToString('N')
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$($product)_is1"
$dest = Join-Path $work 'Тест Java Manager'
$payload = Join-Path $work 'payload'
$setup = Join-Path $work "Java-Version-Manager-$version-setup-x64.exe"
$uninstallAttempted = $false
$opts = @('/VERYSILENT', '/SP-', '/SUPPRESSMSGBOXES', '/NORESTART')
$envBefore = foreach ($name in 'Path', 'JAVA_HOME', 'JDK_HOME') { "$name=" + [Environment]::GetEnvironmentVariable($name, 'User') }

function Invoke-Wizard([string] $Path, [string[]] $Options, [switch] $Refuse) {
    & "$PSScriptRoot/authenticode.ps1" -Path $Path @signing
    $p = Start-Process -FilePath $Path -ArgumentList ($opts + $Options) -WindowStyle Hidden -PassThru
    if (!$p.WaitForExit(90000)) { throw 'Installer timeout' }
    if (($p.ExitCode -eq 0) -eq [bool]$Refuse) { throw "Unexpected installer exit code $($p.ExitCode)" }
}

try {
    [ZipFile]::ExtractToDirectory($zip[0].FullName, $payload)
    foreach ($exe in 'java-manager.exe', 'set-java.exe') {
        & "$PSScriptRoot/authenticode.ps1" -Path (Join-Path $payload $exe) @signing
    }
    & "$PSScriptRoot/setup-art.ps1" -Directory $work
    & $Iscc /Q @compilerOptions "/DProductId=$product" "/DProductVersion=$version" "/DFileVersion=$fileVersion" "/DPortable=$payload" "/DArt=$work" "/DBuildOutput=$work" "$PSScriptRoot/manager.iss"
    if ($LASTEXITCODE -or (Test-Path -LiteralPath $key)) { throw 'Failed to prepare isolated installer' }
    $foreign = [Directory]::CreateDirectory((Join-Path $work 'existing')).FullName
    [File]::WriteAllText("$foreign/keep.txt", 'keep')
    Invoke-Wizard $setup @("/DIR=`"$foreign`"") -Refuse
    if ((Test-Path -LiteralPath $key) -or @(Get-ChildItem -LiteralPath $foreign -Force).Count -ne 1 -or
        [File]::ReadAllText("$foreign/keep.txt") -cne 'keep') { throw 'Foreign directory changed' }
    'PASS refused nonempty folder'
    $install = @("/DIR=`"$dest`"", '/LANG=ru', '/TASKS=startmenu,desktop,console')
    Invoke-Wizard $setup $install
    if (!(Test-Path -LiteralPath $key) -or (Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -cne $version) { throw 'Wrong registration' }
    foreach ($path in "Start/$product.lnk", "Desktop/$product.lnk", "Start/$product CLI.lnk") {
        if (!(Test-Path -LiteralPath (Join-Path $dest $path) -PathType Leaf)) { throw "Missing shortcut $path" }
    }
    "PASS isolated $version registration, Unicode folder and three shortcuts"
    [File]::WriteAllText("$dest/keep.txt", 'keep')
    [File]::Delete("$dest/START-RU.txt")
    Invoke-Wizard $setup @("/DIR=`"$dest`"", '/LANG=en', '/TASKS=startmenu')
    if (!(Test-Path -LiteralPath "$dest/Start/$product.lnk")) { throw 'Missing Start shortcut after repair' }
    if (Test-Path -LiteralPath "$dest/Desktop/$product.lnk") { throw 'Desktop shortcut remained after repair' }
    if (Test-Path -LiteralPath "$dest/Start/$product CLI.lnk") { throw 'Console shortcut remained after repair' }
    foreach ($file in Get-ChildItem -LiteralPath $payload -File -Recurse) {
        $target = Join-Path $dest ([Path]::GetRelativePath($payload, $file.FullName))
        if ((Get-FileHash -LiteralPath $target).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) { throw "Wrong installed file $target" }
    }
    'PASS repair restored all files from the portable archive'
    Invoke-Wizard $setup $install
    $custom = "$dest/Desktop/$product.lnk"
    [File]::AppendAllText($custom, 'modified')
    $digest = (Get-FileHash -LiteralPath $custom).Hash
    Invoke-Wizard $setup @("/DIR=`"$dest`"", '/TASKS=startmenu')
    if ((Get-FileHash -LiteralPath $custom).Hash -ne $digest -or (Test-Path -LiteralPath "$dest/Start/$product CLI.lnk")) {
        throw 'Repair did not distinguish edited and original shortcuts'
    }
    'PASS repair preserved a changed shortcut and removed the unmodified console shortcut'
    Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value 'unknown'
    Invoke-Wizard $setup $install -Refuse
    Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value '99.0.0'
    Invoke-Wizard $setup $install -Refuse
    $stable = ($version -split '-')[0]
    if ($version.Contains('-rc.')) {
        Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $stable
        Invoke-Wizard $setup $install -Refuse
    }
    Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value "$stable-rc.1"
    Invoke-Wizard $setup $install
    if ((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -cne $version) { throw 'Upgrade failed' }
    'PASS refused downgrade and updated a simulated older registration'
    $other = Join-Path $work 'relocated'
    Invoke-Wizard $setup @("/DIR=`"$other`"") -Refuse
    if (Test-Path -LiteralPath "$other/java-manager.exe") { throw 'Unexpected second copy' }
    $uninstaller = (Get-Item -LiteralPath "$dest/unins000.exe").FullName
    $uninstallAttempted = $true
    Invoke-Wizard $uninstaller @()
    'PASS installed uninstaller matched the selected Authenticode policy'
    if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath "$dest/java-manager.exe") -or
        [File]::ReadAllText("$dest/keep.txt") -cne 'keep' -or @(Get-ChildItem -LiteralPath $dest -Filter '*.lnk' -Recurse).Count) { throw 'Cleanup mismatch' }
    $envAfter = foreach ($name in 'Path', 'JAVA_HOME', 'JDK_HOME') { "$name=" + [Environment]::GetEnvironmentVariable($name, 'User') }
    if (Compare-Object $envBefore $envAfter -CaseSensitive) { throw 'User environment changed' }
    'PASS blocked second folder, uninstalled app and shortcuts, preserved unrelated data and user environment'
} finally {
    if (!$uninstallAttempted -and (Test-Path -LiteralPath $key)) {
        $uninstaller = Join-Path $dest 'unins000.exe'
        if (Test-Path -LiteralPath $uninstaller -PathType Leaf) { Invoke-Wizard $uninstaller @() }
    }
    if (!(Test-Path -LiteralPath $key)) { [Directory]::Delete($work, $true) }
}

<#
.SYNOPSIS
Builds both sticks of Scorpion's Rebar: dist\stick (Secure Boot off) and dist\stick-secure-boot.

.DESCRIPTION
Both hold Scorpions-Rebar-Games.exe, the window for the games in Windows.
The Secure Boot stick starts through Fedora's shim, which Microsoft signed; shim starts this program once the
person at the PC has approved the project's key in shim's key manager. On that stick:
  EFI\BOOT\BOOTX64.EFI   Fedora's shim 16.1, unchanged
  EFI\BOOT\mmx64.efi     Fedora's key manager (MokManager), unchanged
  EFI\BOOT\grubx64.efi   this program, signed with the project's key (shim starts that name)
  scorpions-rebar.cer    the project's public key: the file to approve
No fbx64.efi: with it, shim would write boot entries into the PC.

The private key stays in -KeyFolder. It never enters the repository, the stick or a zip; signing
uses a copy in a temporary folder that is deleted at the end.

.PARAMETER KeyFolder
The folder with scorpions-rebar.key (private) and scorpions-rebar.crt.

.EXAMPLE
.\secure-boot\make-stick.ps1 -KeyFolder E:\keys\scorpions-rebar-signing
#>
param([Parameter(Mandatory = $true)][string]$KeyFolder)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = Split-Path -Parent $here
$out = Join-Path $repo 'dist\stick-secure-boot'

# Fedora 45's shim 16.1-1 and its key manager, checked by SHA-256. Microsoft signed this shim
# twice (UEFI CA 2011 and UEFI CA 2023), so it starts on older and newer PCs alike.
$fedora = 'https://dl.fedoraproject.org/pub/fedora/linux/releases/45/Everything/x86_64/os/EFI/BOOT'
$pinned = [ordered]@{
    'BOOTX64.EFI' = '351E131D3C4A636704E9CAE7D1296BAF8A05BECA9922CFEBBFA48933C9BF1AD3'
    'mmx64.efi'   = 'ED4442FA88CCCBA3A9E6A32D21A8F4C56BF5AAB184F1FB9AADDE8D3A9D04DC27'
}

function Find-Tool([string]$name, [string[]]$also) {
    $c = Get-Command $name -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return $c.Source }
    foreach ($p in $also) { if ($p -and (Test-Path $p)) { return $p } }
    throw "$name not found"
}

function Invoke-Tool([string]$exe, [string[]]$arguments) {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path -Leaf $exe) failed ($LASTEXITCODE)" }
}

$openssl = Find-Tool 'openssl.exe' @("$env:ProgramFiles\Git\mingw64\bin\openssl.exe", "$env:ProgramFiles\Git\usr\bin\openssl.exe")
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$newest = Get-ChildItem $kits -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^\d+(\.\d+){3}$' -and (Test-Path (Join-Path $_.FullName 'x64\signtool.exe')) } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
$signtool = Find-Tool 'signtool.exe' @($(if ($newest) { Join-Path $newest.FullName 'x64\signtool.exe' }))

# The key: its certificate must be the one published in this folder.
$key = Join-Path $KeyFolder 'scorpions-rebar.key'
$crt = Join-Path $KeyFolder 'scorpions-rebar.crt'
foreach ($f in $key, $crt) { if (-not (Test-Path $f)) { throw "missing: $f" } }
$published = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (Join-Path $here 'scorpions-rebar.cer')
$given = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 $crt
if ($given.Thumbprint -ne $published.Thumbprint) { throw "the key's certificate is not secure-boot\scorpions-rebar.cer" }

# Fedora's files, fetched once into target\fedora-shim and checked every time.
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$cache = Join-Path $repo 'target\fedora-shim'
New-Item -ItemType Directory -Force $cache | Out-Null
foreach ($name in $pinned.Keys) {
    $file = Join-Path $cache $name
    if (-not (Test-Path $file) -or (Get-FileHash $file -Algorithm SHA256).Hash -ne $pinned[$name]) {
        Invoke-WebRequest -UseBasicParsing -Uri "$fedora/$name" -OutFile $file
    }
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $pinned[$name]) { throw "$name from Fedora is not the expected file" }
}

# The program, built as always; shim needs its .sbat section. And the window for the games.
Push-Location $repo
try { Invoke-Tool 'cargo' @('build', '--release', '--target', 'x86_64-unknown-uefi') } finally { Pop-Location }
Push-Location (Join-Path $repo 'games')
try { Invoke-Tool 'cargo' @('build', '--release') } finally { Pop-Location }
$games = Join-Path $repo 'games\target\release\scorpions-rebar-games.exe'
$built = Join-Path $repo 'target\x86_64-unknown-uefi\release\scorpions-rebar.efi'
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($built))
if (-not $text.Contains("sbat,1,SBAT Version,sbat,1,")) { throw "the program has no .sbat section" }

# Signed in a temporary folder: a passwordless .pfx made from the key, deleted right after.
$temp = Join-Path ([IO.Path]::GetTempPath()) ('rebar-sign-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $temp | Out-Null
$signed = Join-Path $temp 'grubx64.efi'
try {
    $pfx = Join-Path $temp 'key.pfx'
    Invoke-Tool $openssl @('pkcs12', '-export', '-inkey', $key, '-in', $crt, '-out', $pfx, '-passout', 'pass:',
        '-keypbe', 'PBE-SHA1-3DES', '-certpbe', 'PBE-SHA1-3DES', '-macalg', 'sha1')
    Copy-Item $built $signed
    Invoke-Tool $signtool @('sign', '/q', '/fd', 'sha256', '/f', $pfx, $signed)
    Remove-Item $pfx -Force

    # Windows checks the signature too: it must be ours and match the file. The key is not one
    # Windows trusts, so "not trusted" is expected; a wrong hash or signer is not.
    $sig = Get-AuthenticodeSignature -FilePath $signed
    if (-not $sig.SignerCertificate -or $sig.SignerCertificate.Thumbprint -ne $published.Thumbprint) { throw "not signed with the project's key" }
    if ($sig.Status -in @('HashMismatch', 'NotSigned', 'Incompatible', 'NotSupportedFileFormat')) { throw "signature: $($sig.Status)" }

    if (Test-Path $out) { Remove-Item $out -Recurse -Force }
    $boot = Join-Path $out 'EFI\BOOT'
    New-Item -ItemType Directory -Force $boot | Out-Null
    Copy-Item (Join-Path $cache 'BOOTX64.EFI') (Join-Path $boot 'BOOTX64.EFI')
    Copy-Item (Join-Path $cache 'mmx64.efi') (Join-Path $boot 'mmx64.efi')
    Copy-Item $signed (Join-Path $boot 'grubx64.efi')
} finally {
    Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
Copy-Item (Join-Path $here 'scorpions-rebar.cer') $out
Copy-Item (Join-Path $here 'SHIM LICENCES.txt') $out
$plain = Join-Path $repo 'dist\stick'
if (Test-Path $plain) { Remove-Item $plain -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $plain 'EFI\BOOT') | Out-Null
Copy-Item $built (Join-Path $plain 'EFI\BOOT\BOOTX64.EFI')
$version = (Select-String -Path (Join-Path $repo 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
foreach ($stick in @($plain, (Join-Path $repo 'stick')), @($out, $here)) {
    Copy-Item (Join-Path $repo 'LICENSE.md') $stick[0]
    Copy-Item $games (Join-Path $stick[0] 'Scorpions-Rebar-Games.exe')
    $readme = [IO.File]::ReadAllText((Join-Path $stick[1] 'READ ME FIRST.txt')).Replace('{VERSION}', $version)
    [IO.File]::WriteAllText((Join-Path $stick[0] 'READ ME FIRST.txt'), $readme, (New-Object Text.ASCIIEncoding))
    "$($stick[0]), version $version"
    Get-ChildItem $stick[0] -Recurse -File | ForEach-Object {
        '  {0,-28} {1,9} bytes  {2}' -f $_.FullName.Substring($stick[0].Length + 1), $_.Length, (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    }
}

param([switch] $Offline)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Target = 'x86_64-pc-windows-msvc'
$TargetDir = Join-Path $PSScriptRoot 'target'
$BuildArgs = @('build', '--release', '--locked', '--target', $Target, '--target-dir', $TargetDir)
if ($Offline) { $BuildArgs += '--offline' }
Push-Location -LiteralPath $PSScriptRoot
try {
    & cargo @BuildArgs
    if ($LASTEXITCODE -ne 0) { throw 'PetPal build failed.' }
    $Exe = Join-Path $TargetDir "$Target\release\PetPal.exe"
    $Output = Join-Path $TargetDir 'portable'
    New-Item -ItemType Directory -Force -Path $Output | Out-Null
    Copy-Item -LiteralPath $Exe -Destination (Join-Path $Output 'PetPal-windows-x64.exe') -Force

    $Stage = Join-Path $Output ('.portable-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $Stage | Out-Null
    try {
        Copy-Item -LiteralPath $Exe -Destination $Stage
        foreach ($Name in @('assets', 'photos')) {
            Copy-Item -LiteralPath (Join-Path $Root $Name) -Destination $Stage -Recurse
        }
        $Items = Get-ChildItem -LiteralPath $Stage | ForEach-Object FullName
        Compress-Archive -LiteralPath $Items -DestinationPath (Join-Path $Output 'PetPal-windows-x64.zip') -Force
    } finally {
        $ExpectedRoot = (Resolve-Path -LiteralPath $Output).Path.TrimEnd('\') + '\'
        $Resolved = (Resolve-Path -LiteralPath $Stage).Path
        if ($Resolved.StartsWith($ExpectedRoot, [StringComparison]::OrdinalIgnoreCase)) {
            Remove-Item -LiteralPath $Resolved -Recurse -Force
        }
    }
    Get-Item -LiteralPath (Join-Path $Output 'PetPal-windows-x64.exe'), (Join-Path $Output 'PetPal-windows-x64.zip')
} finally {
    Pop-Location
}

$ErrorActionPreference = 'Stop'
$version = '1.620.2'
$sha256 = '70489669C2BBEAF318B62D72B0AC3E753D521387BFC848C9763791C4E920BFCC'
$uri = "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/$version/microsoft.direct3d.d3d12.$version.nupkg"
$destination = Join-Path $PSScriptRoot '../src-tauri/D3D12'
$package = New-TemporaryFile

try {
    Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile $package.FullName -TimeoutSec 60
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $package.FullName).Hash -ne $sha256) {
        throw "Agility SDK $version package hash mismatch."
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($package.FullName)
    try {
        $runtime = $archive.GetEntry('build/native/bin/x64/D3D12Core.dll')
        $license = $archive.GetEntry('LICENSE.txt')
        if ($null -eq $runtime -or $null -eq $license) {
            throw "Agility SDK $version package is missing its x64 runtime or license."
        }
        New-Item -ItemType Directory -Path $destination -Force | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($runtime, (Join-Path $destination 'D3D12Core.dll'), $true)
        [IO.Compression.ZipFileExtensions]::ExtractToFile($license, (Join-Path $destination 'LICENSE.txt'), $true)
    } finally {
        $archive.Dispose()
    }
} finally {
    Remove-Item -LiteralPath $package.FullName
}

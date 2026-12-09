param(
    [Parameter(Mandatory = $true)][string]$Root,
    [Parameter(Mandatory = $true)][string]$OutputDir,
    [string]$Package
)
$ErrorActionPreference = 'Stop'

$version = '1.620.2'
$expected = 'D683FF7F5726906C3F43D299F6CDD4B1CAD22F8329CCD27B3492D0A1413D9904102B8D543419BEC3B3545C86BF49F6A500EBF42D95C999AA0969E5D693032735'
$rootPath = [IO.Path]::GetFullPath($Root)
$outputPath = [IO.Path]::GetFullPath($OutputDir)
if (-not $Package) {
    $Package = Join-Path $rootPath "target/microsoft.direct3d.d3d12.$version.nupkg"
}
$packagePath = [IO.Path]::GetFullPath($Package)
$packageDir = Split-Path -Parent $packagePath
New-Item -ItemType Directory -Force -Path $packageDir, $outputPath | Out-Null

if (-not (Test-Path -LiteralPath $packagePath -PathType Leaf)) {
    $uri = "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/$version/microsoft.direct3d.d3d12.$version.nupkg"
    Write-Host "Downloading Microsoft.Direct3D.D3D12 $version from NuGet..."
    Invoke-WebRequest -Uri $uri -OutFile $packagePath
}
$sha512 = [Security.Cryptography.SHA512]::Create()
try {
    $stream = [IO.File]::OpenRead($packagePath)
    try { $actual = ([BitConverter]::ToString($sha512.ComputeHash($stream))).Replace('-', '') }
    finally { $stream.Dispose() }
} finally { $sha512.Dispose() }
if ($actual -ne $expected) {
    throw "NuGet package SHA-512 mismatch: $actual"
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($packagePath)
try {
    $files = @(
        @{ Entry = 'build/native/bin/x64/D3D12Core.dll'; Name = 'D3D12Core.dll' },
        @{ Entry = 'LICENSE.txt'; Name = 'LICENSE.txt' },
        @{ Entry = 'LICENSE-CODE.txt'; Name = 'LICENSE-CODE.txt' }
    )
    $sdkDir = Join-Path $outputPath 'D3D12'
    New-Item -ItemType Directory -Force -Path $sdkDir | Out-Null
    foreach ($file in $files) {
        $entry = $archive.GetEntry($file.Entry)
        if ($null -eq $entry) { throw "Pinned package is missing $($file.Entry)" }
        $input = $entry.Open()
        $memory = New-Object IO.MemoryStream
        try { $input.CopyTo($memory); $bytes = $memory.ToArray() }
        finally { $input.Dispose(); $memory.Dispose() }

        $destination = Join-Path $sdkDir $file.Name
        if (Test-Path -LiteralPath $destination -PathType Leaf) {
            $existing = [IO.File]::ReadAllBytes($destination)
            $sha = [Security.Cryptography.SHA256]::Create()
            try {
                $same = (
                    [Convert]::ToBase64String($sha.ComputeHash($existing)) -ceq
                    [Convert]::ToBase64String($sha.ComputeHash($bytes))
                )
            } finally { $sha.Dispose() }
            if (-not $same) { throw "Refusing to replace existing, different file: $destination" }
        } else {
            $stream = [IO.File]::Open($destination, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
        Write-Host ("Verified/staged {0} ({1:N0} bytes)" -f $destination, $bytes.Length)
    }
}
finally { $archive.Dispose() }
Write-Host "Agility SDK $version is staged under $sdkDir"

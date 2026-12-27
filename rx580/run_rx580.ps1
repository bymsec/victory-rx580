# RX 580 settings on top of Simo's fork (@Nharzallah). Do not run as administrator:
# an elevated session has its own driver shader cache.
#
# Preferred: run Baslat-RX580.bat from the package root.
# Manual:
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -Output 1280x720
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -DryRun
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -Sound -XmaPriority
#
# D3D12Core.dll (Agility SDK) has to be in a D3D12 folder next to victory.exe.
param(
    [Parameter(Mandatory)][string]$GameDir,
    [string]$Exe = "$PSScriptRoot\..\target\release\victory.exe",
    [string]$Output = '1920x1080',
    [string]$FidelityFxDir = '',
    [switch]$Sound,
    [switch]$XmaPriority,
    [switch]$SunShadow,
    [switch]$KeepQuality,
    [int]$Fg = 0,
    [switch]$NoMenu,
    [double]$MaxGB = 13,
    [double]$MinFreeGB = 2.5,
    [switch]$DryRun,
    [switch]$IndexedMesh
)
$game = Join-Path $GameDir 'game_scarlett_master.exe'
if (-not (Test-Path $game)) { throw "Oyun dosyası bulunamadı: $GameDir klasöründe game_scarlett_master.exe yok." }
if (-not (Test-Path $Exe)) { throw "victory.exe bulunamadı: $Exe. ZIP'i tamamen çıkardığından emin ol." }
$d3d12Core = Join-Path (Split-Path -Parent $Exe) 'D3D12\D3D12Core.dll'
if (-not $DryRun -and -not (Test-Path $d3d12Core)) {
    throw "D3D12Core.dll eksik: $d3d12Core. Resmi Microsoft DirectX Agility SDK dosyasını bu konuma koy."
}
if (-not $DryRun -and (Get-Process victory -ErrorAction SilentlyContinue)) { throw 'Oyun zaten çalışıyor. Önce açık oyunu kapat.' }

Get-ChildItem Env:VICTORY_* | ForEach-Object { Remove-Item "Env:$($_.Name)" }
$settings = @{
    OUTPUT = $Output; UPSCALER = '6'; PANEL = '1'; AMBIENT = '1'; AMBIENT_FLOOR = '0.15'; SKIP_CLEAR = '1'; SKIP_MOVIES = '1'; PROCESS_PRIORITY = 'normal'
    RESIDENCY = '1'; RESIDENCY_LIMITED = '1'; LEVELS_ON_DEMAND = '0'; TEXTURE_POOL = '1'; POOL_BLOCK_MB = '16'
    POOL_SPARE_BLOCKS = '4'; POOL_STAGING_BLOCKS = '2'; RIPE_BLOCKS = '2'; TEXTURE_KEEP = '2'; TEXTURE_OVERFLOW_L0 = '1'
    L0_MAX_MB = '4096'; CARD_ROOM_FOR_TARGETS_MB = '384'; CARD_ROOM_FOR_BUFFERS = '0'; CARD_BUFFERS_MIN_MB = '1'
    BAKE_TEXTURES_MS = '8000'; TEXTURE_NO_WAIT = '1'
    RELAY = '1'; CARD_STEPS = '2'; FILL_TITLE = '1'; WIDE_BACK = '1'; CARD_REHASH_RUNS = '1'; JOIN_COPIES = '1'
    INDIRECT_WINDOW = '1'; RELAY_COPY = '1'; PLACED_ORDER = '1'; INDIRECT_BATCH = '2'; MESH_BATCH = '8'; MESH_SLOT_MB = '32'; JOIN_PARTS = '16'
    CARD_AWAKE = '0'
    MAP_THREADS = '1'; TITLE_HIGHEST = '-1'; THIN = '1'; THIN_THREADS = '4'; LAND_THREADS = '2'; PIPELINE_BOOK = '1'
}
foreach ($k in $settings.Keys) { Set-Item "Env:VICTORY_$k" $settings[$k] }
if ($IndexedMesh) {
    $env:VICTORY_MESH_VS = '1'
    $env:VICTORY_EMU_INDEXED = '1'
}
if (-not $Sound) {
    $env:VICTORY_AUDIO = 'off'
    if ($XmaPriority) { Write-Warning '-XmaPriority requires -Sound; audio remains disabled.' }
} elseif ($XmaPriority) {
    # Optional time-critical priority for the dedicated XMA decode worker.
    # Keep opt-in: on a 4C/8T CPU this can compete with the game and OS.
    $env:VICTORY_XMA_PRIORITY = '1'
}
if ($Fg -ge 2) { $env:VICTORY_IGPU_FG = "$Fg" }
if ($FidelityFxDir) { $env:VICTORY_FIDELITYFX_DIR = $FidelityFxDir }

$patch = @('0x28d0d60=31c0c3:ffc9f7c1f7ffffff0f94c0c3')
if (-not $KeepQuality) {
    $patch += @(
        '0x1c9bea0=31c085c9b980000000c605c48b8b0601909090c4e279f7c9890582578b0683c007890d61578b0689055f578b06c3:31c085c9b980000000c605c48b8b06010f9fc0c4e279f7c9890582578b0683c007890d61578b0689055f578b06c3',
        '0x224360a=b8cdcccc3d8905ebabf107c5f96ec090:c5fa1086d4000000c5fa1105e6abf107',
        '0x2243651=c705f161600400006040909090909090:c5fa10860c010000c5fa1105eb616004',
        '0x2243720=c70526d1d9060000c03f909090:c5fa108684010000e813bcca03',
        '0x1df504d=c5f81105af913608:c5f81105ab913608'
    )
    $patch += @(
        '0x22436ff=31c990909090:8b8e78010000',
        '0x2243715=31c990909090:8b8e78010000',
        '0x22436e9=31c990909090:8a8e7c010000',
        '0x224370a=31c990909090:8b8e80010000',
        '0x2243738=31c931d29090909090909090:8b8e800000008b96b8000000',
        '0x224375c=31c990909090:8b8e6c010000',
        '0x2243751=31c990909090:8b8ea8000000',
        '0x22436c7=31c990909090:8b8e94010000',
        '0x22436d5=31c990909090:8b8e90010000',
        '0x2243602=31c990:8b4e74',
        '0x5702764=39c09090:83797400',
        '0x5b830cf=b80001000090894604b89000000090894608:8b87a00100008946048b87a4010000894608',
        '0x5b83101=31c990909090:8b8fbc010000',
        '0x2243767=31c931d29090909090:8b4e608b96d0000000',
        '0x224361f=31c931d29090909090:8b4e708b9628010000',
        '0x2243639=31c090909090:8b86b0000000',
        '0x1a66060=41b90100000090:448b8f8c010000',
        '0x45f48b=9090909090909090:c5fa5f05457ab605'
    )
    if (-not $SunShadow) {
        $patch += @(
            '0x5705b63=c705cb72dd0200000000:c705cb72dd0204000000',
            '0x97dc50=b90000000083f800:b90400000083f804',
            '0xcc146b=c70000004842:c7003d8d3043',
            '0x1ce8bb7=be0002000083fa03eb0d:be0004000083fa03770d',
            '0x5ad0b19=31c090909090:8b805c010000',
            '0x22436f4=31c990909090:8b8e54010000',
            '0x5ad0a73=31c990909090:8a8e50010000',
            '0x5ad0a87=31c090909090:8a8659010000',
            '0x5ad0a66=c5f857c090909090:c5fa1086bc000000',
            '0x5ad09fd=c5f857c090909090:c5fa1086c4010000',
            '0xcc1a8c=31c990:8b4868',
            '0x2243775=31c99090909090:837e68030f9dc1'
        )
    }
}
$env:VICTORY_PATCH = $patch -join ','

$state = Join-Path $env:LOCALAPPDATA 'victory-rx580'
New-Item -ItemType Directory -Force $state | Out-Null
$skipFile = Join-Path $state 'skip.txt'
if (-not (Test-Path (Join-Path $state 'modmenu.json'))) {
    $first = foreach ($k in 'bvhskin', 'sptrace', 'sprays', 'spfilter', 'spinject', 'killfx') { '%0'; Get-Content (Join-Path $PSScriptRoot "skip\skip_$k.txt") }
    Set-Content $skipFile $first
}
$env:VICTORY_SKIP_FILE = $skipFile

if (-not $DryRun -and -not $NoMenu) {
    $menu = Join-Path $PSScriptRoot 'modmenu\bin\Release\net8.0-windows\modmenu.exe'
    if (Test-Path $menu) { Start-Process $menu } else { Write-Warning 'Mod menü bulunamadı; oyun menüsüz başlayacak.' }
}
if (-not $DryRun) {
    $watch = Start-Job -ArgumentList $MaxGB, $MinFreeGB -ScriptBlock {
        param($maxGB, $minFreeGB)
        Start-Sleep 5
        while ($p = Get-Process victory -ErrorAction SilentlyContinue | Select-Object -First 1) {
            $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB
            if ($p.PrivateMemorySize64 / 1GB -gt $maxGB -or $free -lt $minFreeGB) { Stop-Process -Id $p.Id -Force; return 'closed by the memory watchdog' }
            Start-Sleep 2
        }
    }
}
$runArgs = @('run') + $(if (-not $DryRun) { '--execute' }) + @('--console', 'series-s', $game)
& $Exe @runArgs
$code = $LASTEXITCODE
if (-not $DryRun) { Receive-Job $watch -Wait -AutoRemoveJob }
"exit code $code"

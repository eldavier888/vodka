param(
    # Where the live install is.
    [string]$Root = 'E:\LarpVodka',
    # Seconds of measured window after the warm-up.
    [int]$Seconds = 45,
    # Seconds of warm-up, discarded (pipelines, streaming, camera settle).
    [int]$Warmup = 20,
    # Name of this run, used in the report file.
    [string]$Tag = 'run',
    # Two tags to compare, e.g. -Compare native,fsr09. Runs nothing.
    [string]$Compare = ''
)
# A repeatable benchmark for the layer, with no external tools.
#
# The layer logs one line per frame while LARP_HITCH_MS is set: dt_ms (the
# frame interval) and its split (prep_ms, gpu_wait_ms, copies, copyback,
# pso_wait). With LARP_HITCH_MS=0 every frame is logged, so this reads a
# real frame-time series out of the game's own log: percentiles, 1% low,
# and where the time went. Set LARP_HITCH_MS=0 in the launcher for a
# benchmarking profile (see bench-override.cmd in the install).
#
# The scene is kept still: the idle camera is defeated by alternating W and
# S, which cancel out, as sample.ps1 does. The report records the draw
# count so two runs can be checked for the same scene; 1% low and p99 are
# only comparable when the draws are close.
#
# Examples:
#   .\bench.ps1 -Tag native
#   .\bench.ps1 -Tag fsr09 -Seconds 60
#   .\bench.ps1 -Compare native,fsr09

$ErrorActionPreference = 'Stop'
$benchDir = Join-Path $Root 'bench'
New-Item -ItemType Directory -Force -Path $benchDir | Out-Null

function Get-Runs {
    Get-ChildItem $benchDir -Filter '*.json' | ForEach-Object {
        Get-Content $_.FullName -Raw | ConvertFrom-Json
    } | Sort-Object started
}

function Pct([double[]]$sorted, [double]$p) {
    if ($sorted.Count -eq 0) { return 0 }
    $i = [Math]::Min($sorted.Count - 1, [Math]::Max(0, [Math]::Ceiling($p / 100.0 * $sorted.Count) - 1))
    $sorted[$i]
}

function Show-Table($runs) {
    $fmt = '{0,-10} {1,7} {2,7} {3,7} {4,7} {5,7} {6,7} {7,7} {8,7}'
    $fmt -f 'tag', 'base', 'p50', 'p95', 'p99', '1%low', 'max', 'draws', 'gpu'
    foreach ($r in $runs) {
        $fmt -f $r.tag, ('{0:N1}' -f $r.baseFps), ('{0:N1}' -f $r.p50ms), ('{0:N1}' -f $r.p95ms),
            ('{0:N1}' -f $r.p99ms), ('{0:N1}' -f $r.onePercentLow), ('{0:N1}' -f $r.maxMs),
            ('{0:N0}' -f $r.draws), ('{0:N1}' -f $r.gpuMs)
    }
}

if ($Compare) {
    $tags = $Compare.Split(',') | ForEach-Object { $_.Trim() }
    # The newest run of each tag: an earlier one may have been taken in a
    # menu or with a different scene.
    $runs = foreach ($t in $tags) {
        Get-Runs | Where-Object { $_.tag -eq $t } | Sort-Object started | Select-Object -Last 1
    }
    if (-not $runs) { throw "no runs for tags: $Compare" }
    Show-Table $runs
    if ($runs.Count -eq 2) {
        $a, $b = $runs
        Write-Output ''
        Write-Output ("delta {0} -> {1}: base {2:+0.0;-0.0} fps, p95 {3:+0.0;-0.0} ms, p99 {4:+0.0;-0.0} ms, 1% low {5:+0.0;-0.0} fps, draws {6:+0;-0}" -f `
            $a.tag, $b.tag, ($b.baseFps - $a.baseFps), ($b.p95ms - $a.p95ms), ($b.p99ms - $a.p99ms),
            ($b.onePercentLow - $a.onePercentLow), ($b.draws - $a.draws))
        if ([Math]::Abs($b.draws - $a.draws) -gt [Math]::Max(50, 0.1 * $a.draws)) {
            Write-Output 'WARNING: the draw counts differ by more than 10% - the scenes are not the same, so the percentiles are not comparable.'
        }
    }
    return
}

$p = Get-Process -Name larp -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { throw 'the game is not running' }
$log = (Get-ChildItem (Join-Path $Root 'logs') -Filter 'larp-*.log' | Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
if (-not $log) { throw "no log in $Root\logs" }

# Wait for the world: a menu or loading screen renders a handful of draws and
# is capped at the frame rate, so a window taken there measures the menu, not
# the scene. Poll the layer's five-second lines until the draw count is a
# world's.
Write-Output 'waiting for the world (draws >= 500)...'
$deadline = (Get-Date).AddSeconds(180)
$inWorld = $false
while ((Get-Date) -lt $deadline) {
    $tail = (Get-Content $log -Tail 40) -replace '\x1b\[[0-9;]*[A-Za-z]', ''
    $line = $tail | Select-String -Pattern ' fps, .*?(\d+) draws/frame' | Select-Object -Last 1
    if ($line -and [int]$line.Matches[0].Groups[1].Value -ge 500) { $inWorld = $true; break }
    Start-Sleep -Seconds 3
}
if (-not $inWorld) { throw 'the game did not reach the world within 180 s (draws stayed under 500)' }
Write-Output 'in the world'

# Per-frame logging is opt-in: without it only frames over the threshold are
# in the log, and the percentiles below the threshold cannot be measured.
$probe = (Get-Content $log -Tail 3000) -replace '\x1b\[[0-9;]*[A-Za-z]', ''
$hitch = $probe | Select-String -Pattern 'hitch: frame interval exceeded threshold dt_ms=' | Select-Object -Last 1
if (-not $hitch) {
    Write-Output 'NOTE: no per-frame lines in the log. Set LARP_HITCH_MS=0 in the launcher (bench-override.cmd) and relaunch for percentiles; this run will report 5-second averages only.'
}

Add-Type -Namespace Bench -Name Input -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr e);
'@
$h = $p.MainWindowHandle

Write-Output "[$Tag] warm-up ${Warmup}s, then ${Seconds}s measured"
$warmEnd = (Get-Date).AddSeconds($Warmup)
while ((Get-Date) -lt $warmEnd) {
    [Bench.Input]::SetForegroundWindow($h) | Out-Null
    [Bench.Input]::keybd_event(0x57, 0x11, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [Bench.Input]::keybd_event(0x57, 0x11, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    [Bench.Input]::keybd_event(0x53, 0x1F, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [Bench.Input]::keybd_event(0x53, 0x1F, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 760
}

$started = (Get-Date).ToUniversalTime()
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
    [Bench.Input]::SetForegroundWindow($h) | Out-Null
    [Bench.Input]::keybd_event(0x57, 0x11, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [Bench.Input]::keybd_event(0x57, 0x11, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    [Bench.Input]::keybd_event(0x53, 0x1F, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [Bench.Input]::keybd_event(0x53, 0x1F, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 760
}
Start-Sleep -Seconds 1

$stamp = $started.ToString('yyyy-MM-ddTHH:mm:ss')
$lines = (Get-Content $log) -replace '\x1b\[[0-9;]*[A-Za-z]', '' | Where-Object {
    $_.Length -gt 30 -and $_.Substring(0, 19) -ge $stamp
}

$dt = New-Object System.Collections.Generic.List[double]
$prep = New-Object System.Collections.Generic.List[double]
$gpuWait = New-Object System.Collections.Generic.List[double]
$draws = New-Object System.Collections.Generic.List[int]
$fpsAvg = New-Object System.Collections.Generic.List[double]
$gpuMs = New-Object System.Collections.Generic.List[double]

foreach ($line in $lines) {
    $m = [regex]::Match($line, 'hitch: frame interval exceeded threshold dt_ms=([\d.]+) present_ms=[\d.]+ dlssfg_ms=[\d.]+ prep_ms=([\d.]+).*?gpu_wait_ms=([\d.]+).*?draws=(\d+)')
    if ($m.Success) {
        $dt.Add([double]$m.Groups[1].Value); $prep.Add([double]$m.Groups[2].Value)
        $gpuWait.Add([double]$m.Groups[3].Value); $draws.Add([int]$m.Groups[4].Value)
        continue
    }
    $f = [regex]::Match($line, ' ([\d.]+) fps, [\d.]+ ms/frame .*?; ([\d.]+) ms on the GPU.*?(\d+) draws/frame')
    if ($f.Success) {
        $fpsAvg.Add([double]$f.Groups[1].Value); $gpuMs.Add([double]$f.Groups[2].Value)
        if ($draws.Count -eq 0) { $draws.Add([int]$f.Groups[3].Value) }
    }
}

if ($dt.Count -lt 30 -and $fpsAvg.Count -eq 0) { throw 'no frame lines in the measured window - is the game in the world?' }
$sorted = @($dt | Sort-Object)
$onePct = 0.0
$baseFps = 0.0
if ($sorted.Count -gt 0) {
    $n = [Math]::Max(1, [int][Math]::Ceiling($sorted.Count / 100.0))
    $onePct = [Math]::Round(1000.0 / ($sorted[($sorted.Count - $n)..($sorted.Count - 1)] | Measure-Object -Average).Average, 1)
    $baseFps = [Math]::Round(1000.0 / $sorted[[int]($sorted.Count / 2)], 1)
}
# The five-second lines are only the fallback: they can include a menu or a
# loading screen inside the window, while the per-frame series cannot.
if ($sorted.Count -le 30 -and $fpsAvg.Count -gt 0) {
    $baseFps = [Math]::Round(($fpsAvg | Measure-Object -Average).Average, 1)
}

$result = [pscustomobject]@{
    tag          = $Tag
    started      = $started.ToString('o')
    seconds      = $Seconds
    frames       = $dt.Count
    baseFps      = $baseFps
    p50ms        = if ($sorted.Count) { [Math]::Round((Pct $sorted 50), 1) } else { 0 }
    p95ms        = if ($sorted.Count) { [Math]::Round((Pct $sorted 95), 1) } else { 0 }
    p99ms        = if ($sorted.Count) { [Math]::Round((Pct $sorted 99), 1) } else { 0 }
    onePercentLow = $onePct
    maxMs        = if ($sorted.Count) { [Math]::Round($sorted[$sorted.Count - 1], 1) } else { 0 }
    prepMs       = if ($prep.Count) { [Math]::Round(($prep | Measure-Object -Average).Average, 2) } else { 0 }
    gpuWaitMs    = if ($gpuWait.Count) { [Math]::Round(($gpuWait | Measure-Object -Average).Average, 2) } else { 0 }
    gpuMs        = if ($gpuMs.Count) { [Math]::Round(($gpuMs | Measure-Object -Average).Average, 2) } else { 0 }
    draws        = if ($draws.Count) { [Math]::Round(($draws | Measure-Object -Average).Average, 0) } else { 0 }
    drawsMin     = if ($draws.Count) { ($draws | Measure-Object -Minimum).Minimum } else { 0 }
    drawsMax     = if ($draws.Count) { ($draws | Measure-Object -Maximum).Maximum } else { 0 }
    log          = Split-Path $log -Leaf
}

$file = Join-Path $benchDir ('{0}-{1}.json' -f $started.ToString('yyyyMMdd-HHmmss'), $Tag)
$result | ConvertTo-Json | Set-Content -Path $file -Encoding UTF8

Show-Table @($result)
Write-Output ''
Write-Output ("frames {0}  draws {1} ({2}..{3})  prep {4} ms  gpu wait {5} ms  gpu {6} ms" -f `
    $result.frames, $result.draws, $result.drawsMin, $result.drawsMax, $result.prepMs, $result.gpuWaitMs, $result.gpuMs)
Write-Output "saved $file"

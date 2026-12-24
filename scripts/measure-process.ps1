#Requires -Version 5.1
param(
    [Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)]
    [string[]]$Command
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ($Command.Count -eq 0) {
    throw "Usage : powershell -File scripts/measure-process.ps1 .\\iwd-clicker-counter.exe"
}

$invariant = [System.Globalization.CultureInfo]::InvariantCulture
$process = Start-Process -FilePath $Command[0] `
    -ArgumentList ($Command | Select-Object -Skip 1) `
    -PassThru

Write-Output "# os=$([System.Environment]::OSVersion.VersionString)"
Write-Output "# pid=$($process.Id) command=$($Command -join ' ')"
Write-Output "# cpu_percent: 100 = un coeur, non normalise par le nombre de coeurs"
Write-Output "timestamp,working_set_kib,cpu_percent"

$samples = 0
$maxRss = 0.0
$sumRss = 0.0
$maxCpu = 0.0
$sumCpu = 0.0
$previousCpu = $process.UserProcessorTime.TotalSeconds + $process.PrivilegedProcessorTime.TotalSeconds
$previousTime = [System.DateTimeOffset]::UtcNow

try {
    while ($true) {
        Start-Sleep -Seconds 1
        $process.Refresh()
        if ($process.HasExited) {
            break
        }

        $currentCpu = $process.UserProcessorTime.TotalSeconds + $process.PrivilegedProcessorTime.TotalSeconds
        $now = [System.DateTimeOffset]::UtcNow
        $elapsed = ($now - $previousTime).TotalSeconds
        $cpu = if ($elapsed -gt 0) {
            (($currentCpu - $previousCpu) / $elapsed) * 100.0
        } else {
            0.0
        }
        $rss = [math]::Round($process.WorkingSet64 / 1024.0, 0)
        $timestamp = $now.ToLocalTime().ToString("yyyy-MM-ddTHH:mm:sszzz", $invariant)
        Write-Output ("{0},{1},{2}" -f $timestamp, $rss.ToString($invariant), $cpu.ToString("F6", $invariant))

        $samples += 1
        $maxRss = [math]::Max($maxRss, $rss)
        $sumRss += $rss
        $maxCpu = [math]::Max($maxCpu, $cpu)
        $sumCpu += $cpu
        $previousCpu = $currentCpu
        $previousTime = $now
    }
} finally {
    $process.Refresh()
    if (-not $process.HasExited) {
        Stop-Process -Id $process.Id -Force
    }
}

$averageRss = if ($samples -gt 0) { $sumRss / $samples } else { 0.0 }
$averageCpu = if ($samples -gt 0) { $sumCpu / $samples } else { 0.0 }
Write-Output ("#Samples={0} working_set_max_kib={1} working_set_moyen_kib={2} cpu_moyen_pourcent={3} cpu_max_pourcent={4}" -f `
    $samples,
    $maxRss.ToString($invariant),
    $averageRss.ToString("F3", $invariant),
    $averageCpu.ToString("F6", $invariant),
    $maxCpu.ToString("F6", $invariant))
Write-Output "# Mesure processus et threads uniquement : ni FPS, ni frame times, ni latence en jeu."

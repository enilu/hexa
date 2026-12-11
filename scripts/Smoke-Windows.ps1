$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $projectRoot 'dist\windows\Hexa.exe'
$dataDir = Join-Path $projectRoot ("artifacts\verification\smoke-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
$process = Start-Process -FilePath $exe -ArgumentList @('--data-dir', $dataDir) -WindowStyle Hidden -PassThru
$samples = @()
try {
    Start-Sleep -Seconds 3
    $process.Refresh()
    if ($process.HasExited) { throw 'Production application exited during startup' }
    $cpuStart = $process.TotalProcessorTime.TotalSeconds
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    for ($i = 0; $i -lt 6; $i++) {
        Start-Sleep -Seconds 1
        $process.Refresh()
        if ($process.HasExited) { throw 'Production application exited during smoke test' }
        $tcp = @(Get-NetTCPConnection -ErrorAction Stop | Where-Object { $_.OwningProcess -eq $process.Id })
        $udp = @(Get-NetUDPEndpoint -ErrorAction Stop | Where-Object { $_.OwningProcess -eq $process.Id })
        if ($tcp.Count -ne 0 -or $udp.Count -ne 0) { throw 'Unexpected network endpoint in application process' }
        $samples += [PSCustomObject]@{ WorkingSetBytes = $process.WorkingSet64; TcpEndpoints = $tcp.Count; UdpEndpoints = $udp.Count }
    }
    $process.Refresh()
    $report = [PSCustomObject]@{
        ExecutableSHA256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
        State = 'Production build, empty isolated local directory, creation screen, no input automation'
        NetworkSamples = $samples
        ObservationSeconds = [Math]::Round($timer.Elapsed.TotalSeconds, 2)
        IdleCpuPercentOfOneCore = [Math]::Round(100 * ($process.TotalProcessorTime.TotalSeconds - $cpuStart) / $timer.Elapsed.TotalSeconds, 2)
        Note = 'Endpoint sampling is a bounded smoke test, not proof of all possible behavior.'
    }
    $report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $projectRoot 'artifacts\verification\gpui-production-smoke.json') -Encoding utf8
    $report | ConvertTo-Json -Depth 5
} finally {
    if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
    $process.Dispose()
}

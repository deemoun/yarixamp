# Only scan the two public binaries. Never start the installer or player here.
param([Parameter(Mandatory)][string] $Directory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$files = @(Get-ChildItem -LiteralPath $Directory -File -Filter 'YarixAmp-*-Windows-x86_64*' |
    Where-Object { $_.Extension -in '.msi', '.exe' })
$player = @($files | Where-Object Name -like '*-x86_64.exe')
if ($files.Count -ne 2 -or $player.Count -ne 1 -or
    ($files.Name -notcontains ($player[0].BaseName + '.msi') -and
     $files.Name -notcontains ($player[0].BaseName + '-Setup.exe'))) {
    throw 'Expected a matching Windows player and installer'
}

# A fresh hosted runner can lose the Defender RPC connection during a signature update.
for ($attempt = 1; $attempt -le 3; $attempt++) {
    try {
        Update-MpSignature -UpdateSource MMPC
        break
    } catch {
        if ($attempt -eq 3 -or $_.FullyQualifiedErrorId -notlike 'HRESULT 0x800706be,*') { throw }
        Write-Warning 'Defender signature update lost its RPC connection. Retrying in 45 seconds.'
        Start-Sleep -Seconds 45
    }
}
$status = Get-MpComputerStatus
Write-Host "Defender engine $($status.AMEngineVersion), definitions $($status.AntivirusSignatureVersion) updated $($status.AntivirusSignatureLastUpdated)"
if (!$status.AMServiceEnabled -or !$status.AntivirusEnabled -or
    !$status.AntivirusSignatureLastUpdated -or $status.AntivirusSignatureLastUpdated -lt (Get-Date).AddHours(-48)) {
    throw 'Defender is unavailable or definitions are stale'
}
$scanner = Join-Path $env:ProgramFiles 'Windows Defender\MpCmdRun.exe'
$failed = @()
foreach ($file in $files) {
    if (!$file.Length) { throw "Empty file: $file" }
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
    Write-Host "$hash  $($file.Name)"
    if ($env:GITHUB_OUTPUT) {
        $key = if ($file.Name -ne $player[0].Name) { 'setup' } else { 'player' }
        "${key}=$hash" | Out-File -FilePath $env:GITHUB_OUTPUT -Encoding utf8 -Append
    }
    # Custom report-only scans ignore runner exclusions and include archives.
    & $scanner -Scan -ScanType 3 -File $file.FullName -DisableRemediation
    $code = $LASTEXITCODE
    if ($code -ne 0 -or (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne $hash) {
        $failed += "$($file.Name) (exit $code)"
    }
}
if ($failed.Count) { throw "Detection, scan error or changed file: $($failed -join ', ')" }

# Lanzador de ORVITAL para PowerShell: delega en ./orv usando Git Bash.
$bash = Get-Command bash -ErrorAction SilentlyContinue
if (-not $bash) {
    $git = Get-Command git -ErrorAction SilentlyContinue
    if ($git) { $candidate = Join-Path (Split-Path (Split-Path $git.Source)) 'bin\bash.exe' }
    if ($candidate -and (Test-Path $candidate)) { $bash = $candidate } else {
        Write-Error 'Se necesita bash (Git for Windows o WSL).'; exit 2
    }
} else { $bash = $bash.Source }
& $bash (Join-Path $PSScriptRoot 'orv') @args
exit $LASTEXITCODE

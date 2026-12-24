# Finds a working Python 3 and runs uf.py. The Microsoft Store stub is skipped because it fails --version.
# Before 7.3, PowerShell drops double quotes inside arguments to programs unless they are escaped.
$forward = @($args)
if ($PSVersionTable.PSVersion -lt [version]'7.3') {
    $forward = @($args | ForEach-Object { "$_" -replace '(\\*)"', '$1$1\"' })
}
foreach ($candidate in 'python', 'py', 'python3') {
    if (-not (Get-Command $candidate -ErrorAction SilentlyContinue)) { continue }
    try { $version = & $candidate --version } catch { continue }
    if ("$version" -match '^Python 3') {
        & $candidate "$PSScriptRoot\uf.py" @forward
        exit $LASTEXITCODE
    }
}
Write-Error 'Python 3.10 or newer was not found on PATH.'
exit 1

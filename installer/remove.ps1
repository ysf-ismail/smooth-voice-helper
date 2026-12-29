# Takes Smooth Voice Helper off the laptop. The Windows taskbar comes back. Only what its setup has put there goes away: every
# file is named below or in installed.txt. Python, the Antigravity CLI, the Google login and the settings and lists stay.
# While anything of it cannot be deleted, this script, its list and the entry in "Installed apps" stay, to run it again.
#   remove.ps1 -DryRun     only says what it would do
#   remove.ps1 -FromApps   how "Installed apps" starts it: the window waits at the end
param([switch]$DryRun, [switch]$Load, [switch]$FromApps)
$ErrorActionPreference = 'Continue'
$app = Join-Path $env:LOCALAPPDATA 'Programs\Smooth'
$exe = Join-Path $app 'smooth.exe'
$own = Join-Path $env:LOCALAPPDATA 'Programs\Hey Gemini'
$notes = Join-Path $own 'installed.txt'
$desk = [Environment]::GetFolderPath('Desktop')
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'

function Change([string]$text, [scriptblock]$what) {
    if ($DryRun) { Write-Host "  would: $text" -ForegroundColor Yellow } else { Write-Host "  $text"; & $what }
}
function Remove-One([string]$path) { if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue } }
# A folder with all that is in it. Never through a link to somewhere else.
function Remove-Tree([string]$path) {
    $i = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if ($i -and $i.PSIsContainer -and -not ($i.Attributes -band [IO.FileAttributes]::ReparsePoint)) { Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction SilentlyContinue }
}
function Remove-Empty([string]$path) { if ((Test-Path -LiteralPath $path) -and -not (Get-ChildItem -LiteralPath $path -Force)) { Remove-Item -LiteralPath $path } }
# The speech models, but only those that the setup fetched, and only a folder that has the name of one of them.
function Get-Models([string[]]$lines) {
    foreach ($l in $lines) {
        if ($l -match '^model ([A-Za-z]:[\\/].+[\\/](models--Systran--faster-whisper-(base|small)))$' -and $l -notmatch '\.\.') { $Matches[1] }
    }
}

# The files of the program that the setup put into its folder.
function Get-Ours([string[]]$lines) {
    $wake = @($lines | Where-Object { $_ -match '^wake/[\w.-]+$' })
    foreach ($f in @('smooth.exe', 'ears.txt', 'ears.py', 'speak.py') + $wake) { Join-Path $app $f }
    foreach ($f in 'python.exe', 'python312.dll', 'python3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'python312._pth') { "$app\ears\$f" }
}
# What should be gone and is still there.
function Get-Left([string[]]$lines) {
    @(Get-Ours $lines) + "$own\packages" + "$own\packages.new" + "$own\before-update" + @(Get-Models $lines) | Where-Object { Test-Path -LiteralPath $_ }
}
function Remove-Files([string[]]$lines) {
    foreach ($f in Get-Ours $lines) { Remove-One $f }
    foreach ($d in "$app\wake", "$app\ears", $app) { Remove-Empty $d }
    Remove-Tree "$own\packages"
    Remove-Tree "$own\packages.new"
    Remove-Tree "$own\before-update"
    foreach ($m in Get-Models $lines) {
        Remove-Tree $m
        Remove-Tree (Join-Path (Split-Path $m) ('.locks\' + (Split-Path $m -Leaf)))
    }
}
# Only when everything else is gone: the remover, its list, and last the entry in "Installed apps".
function Remove-Self {
    if ($back) { foreach ($f in 'bring-taskbar-back.ps1', 'Bring my taskbar back.cmd') { Remove-One (Join-Path $own $f) } }
    foreach ($f in 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'OUR-CHANGES.md', 'Remove Hey Gemini.cmd', 'remove.ps1', 'installed.txt') { Remove-One (Join-Path $own $f) }
    Remove-Empty $own
    Remove-Item "$reg\Uninstall\Smooth" -Recurse -ErrorAction SilentlyContinue
}
function Invoke-Rescue([string]$script) { & $script }

function Main {
    if (-not (Test-Path -LiteralPath $notes) -or [IO.File]::ReadAllLines($notes) -notcontains 'hey gemini') {
        Write-Host 'Smooth Voice Helper was not installed by its setup here, so nothing is removed.'
        if (-not $DryRun) { $script:code = 1; return }
    }
    $lines = @(); if (Test-Path -LiteralPath $notes) { $lines = [IO.File]::ReadAllLines($notes) }

    if ((Test-Path -LiteralPath $exe) -or $DryRun) {
        Change 'end the bar and bring the Windows taskbar back' {
            # If Claude Code was connected in the settings, it gets back the line it had. Else this does nothing.
            Start-Process $exe '--claude-undo' -Wait
            Start-Process $exe '--quit' -Wait
            Start-Process $exe '--restore' -Wait
        }
    }
    # Nobody has shown the Windows taskbar again: the program is gone already, or Windows did not let it start.
    $back = $true
    if (-not $DryRun -and (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'Smooth\taskbar.txt'))) {
        $rescue = @($PSScriptRoot, $own | ForEach-Object { Join-Path $_ 'bring-taskbar-back.ps1' } | Where-Object { Test-Path -LiteralPath $_ })[0]
        $said = if ($rescue) { @(Invoke-Rescue $rescue) } else { @() }
        $said | ForEach-Object { Write-Host "  $_" }
        $back = $said -contains 'Your normal taskbar is back.'
    }
    Change 'wait for its helpers to end' {
        foreach ($i in 1..40) {
            if (-not (Get-Process smooth, python -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -or $_.Path -eq "$app\ears\python.exe" })) { break }
            Start-Sleep -Milliseconds 250
        }
    }
    Change 'take away the start with Windows, the shortcut and the two icons on the Desktop' {
        foreach ($k in 'Run', 'Explorer\StartupApproved\Run') { Remove-ItemProperty "$reg\$k" -Name Smooth -ErrorAction SilentlyContinue }
        Remove-One (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Smooth.lnk')
        Remove-One "$desk\Hey Gemini on - off.lnk"
        if ($back) { Remove-One "$desk\Bring my taskbar back.lnk" }
    }
    Change "delete the program in $app and what the setup put into $own" { Remove-Files $lines }
    $models = @(Get-Models $lines)
    if ($models) { Change ('delete the speech models that the setup fetched: ' + ($models -join ', ')) { } }
    if ($DryRun) {
        Write-Host '  would: if all of that is gone, delete the remover, its list and the entry in "Installed apps"' -ForegroundColor Yellow
        Write-Host 'DRY RUN finished. Nothing was changed.' -ForegroundColor Yellow; return
    }

    $left = @(Get-Left $lines)
    if (-not $left) { Remove-Self }
    Write-Host ''
    if ($back) { Write-Host 'The Windows taskbar is back.' }
    else { Write-Host "The Windows taskbar is NOT back yet. Restart the laptop: Windows shows it again. If not: `"Bring my taskbar back.cmd`" is still in $own" -ForegroundColor Red }
    if ($left) {
        $script:code = 1
        Write-Host 'NOT EVERYTHING IS REMOVED. Still there, perhaps because it was in use:' -ForegroundColor Red
        $left | ForEach-Object { Write-Host "  $_" }
        Write-Host 'Restart the laptop, then remove it once more: Windows, Settings, Apps, Installed apps, "Smooth Voice Helper",'
        Write-Host "or `"Remove Hey Gemini`" in $own"
    } else {
        Write-Host 'Smooth Voice Helper is removed.'
        $others = @(Get-ChildItem -LiteralPath $app, $own -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike 'bring*taskbar*' -and $_.Name -ne 'Bring my taskbar back.cmd' })
        if ($others) { Write-Host "$($others.Count) files that are not ours stay in $app or $own" }
    }
    Write-Host ''
    Write-Host 'These stay, because they are yours. Remove them yourself if you do not need them:'
    Write-Host '  - Python 3.12: Windows, Settings, Apps, Installed apps'
    Write-Host '  - the Visual C++ runtime of Microsoft, in the same place. Other programs may need it.'
    Write-Host '  - the Antigravity CLI with your Google login: antigravity.google says how it is removed'
    Write-Host "  - your settings, to-dos and reminders: $(Join-Path $env:LOCALAPPDATA 'Smooth')"
}

if ($Load) { return }
$script:code = 0
try { Main }
catch { $script:code = 1; Write-Host "STOPPED: $($_.Exception.Message)" -ForegroundColor Red }
if ($FromApps) { Write-Host ''; $null = Read-Host 'Press Enter to close this window' }
exit $script:code

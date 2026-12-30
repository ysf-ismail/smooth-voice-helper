# Installs Smooth Voice Helper (one says "Hey Gemini") for the person who is signed in to this laptop. Started by "Install Hey Gemini.cmd".
#
#   setup.ps1            asks once, then does it. It can be run again: what is there already is left as it is. Over an older
#                        version it is an update: settings, to-dos, notes and the login stay, and if a step fails the old
#                        version is put back
#   setup.ps1 -DryRun    only looks, and says what it would do. It changes nothing, downloads nothing and starts nothing
#   setup.ps1 -CheckGemini   what "Check Gemini.cmd" starts, later: the check again, and Gemini on or off after it
#
# It asks for no administrator rights. The only exception is a part of Microsoft that most laptops have already (step 1
# says so if it is missing). It never reads, shows or copies a login.
#
# Where things go:
#   %LOCALAPPDATA%\Programs\Smooth        the program, its two helpers, the files for its name, a copy of Python's own files
#   %LOCALAPPDATA%\Programs\Hey Gemini    the packages of the helpers, the remover, and a note of what was put here
#   %LOCALAPPDATA%\Smooth                 the settings and lists of the program
#   %USERPROFILE%\.cache\huggingface      the two speech models, where every program looks for them
param([switch]$DryRun, [switch]$Load, [switch]$CheckGemini)
$ErrorActionPreference = 'Stop'

$here = $PSScriptRoot
$app = Join-Path $env:LOCALAPPDATA 'Programs\Smooth'
$exe = Join-Path $app 'smooth.exe'
$own = Join-Path $env:LOCALAPPDATA 'Programs\Hey Gemini'
$packages = Join-Path $own 'packages'
$notes = Join-Path $own 'installed.txt'
$config = Join-Path $env:LOCALAPPDATA 'Smooth\config.toml'
$link = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Smooth.lnk'
$desk = [Environment]::GetFolderPath('Desktop')
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
$version = '1.2'
# The version from before, as it was, while an update runs.
$kept = Join-Path $own 'before-update'
# What Python's own folder has to have, to be copied for the helper that listens.
$five = 'python.exe', 'python312.dll', 'python3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'
$needs = 4GB
# The two files that turn sound into numbers for the name. They are not ours, so they come from their maker, as they were tried.
$from = 'https://github.com/dscripka/openWakeWord/releases/download/v0.5.1/'
$sound = [ordered]@{
    'melspectrogram.onnx'  = 'ba2b0e0f8b7b875369a2c89cb13360ff53bac436f2895cced9f479fa65eb176f'
    'embedding_model.onnx' = '70d164290c1d095d1d4ee149bc5e00543250a7316b59f31d056cff7bd3075c1f'
}
$script:step = 0
$script:was = $false
$script:old = ''
$script:swap = $false
$script:on = $false
$script:want = $true
$script:icons = @()

# ---- small tools

function Say([string]$text) { Write-Host $text }
function Step([string]$text) { $script:step++; Write-Host ''; Write-Host "Step $($script:step) of 10: $text" -ForegroundColor Cyan }
# Everything that changes something goes through this, so that a dry run cannot forget one of them.
function Change([string]$text, [scriptblock]$what) {
    if ($DryRun) { Write-Host "  would: $text" -ForegroundColor Yellow } else { Write-Host "  $text"; & $what }
}
function Stop-Here([string]$why) { throw $why }
# In a dry run it goes on, to show the rest too.
function Refuse([string]$why) { if ($DryRun) { Write-Host "  A real run would stop here: $why" -ForegroundColor Red } else { Stop-Here $why } }
function Has-Note([string]$line) { (Test-Path -LiteralPath $notes) -and ([IO.File]::ReadAllLines($notes) -contains $line) }
function Add-Note([string]$line) {
    New-Item -ItemType Directory -Force $own | Out-Null
    if (-not (Has-Note $line)) { [IO.File]::AppendAllText($notes, "$line`r`n") }
}
function Remove-Note([string]$line) {
    if (-not (Has-Note $line)) { return }
    [IO.File]::WriteAllLines("$notes.new", [string[]]@([IO.File]::ReadAllLines($notes) | Where-Object { $_ -ne $line }))
    Move-Item -LiteralPath "$notes.new" $notes -Force
}
# A program with words in this window. Its last number decides.
function Run-Tool([string]$what, [string]$file, [string[]]$say) {
    & $file $say | Out-Host
    if ($LASTEXITCODE -ne 0) { Stop-Here "$what did not work (number $LASTEXITCODE). The lines above say more." }
}
function Run-Smooth([string]$file, [string]$what) {
    # Not with -Wait: that would also wait for the bar it starts, which never ends.
    try { $p = Start-Process $file $what -PassThru } catch { Stop-Here "Windows did not start the program: $($_.Exception.Message)" }
    $null = $p.Handle
    if (-not $p.WaitForExit(120000)) { Stop-Here "smooth.exe $what did not finish within two minutes." }
    if ($p.ExitCode -ne 0) { Stop-Here "smooth.exe $what ended with $($p.ExitCode)." }
}
function Get-Bars { @(Get-Process smooth -ErrorAction SilentlyContinue) }
# Started by Explorer, so that it does not end together with this window, and gets fresh settings from Windows.
function Start-Bar { Start-Process explorer.exe ('"' + $link + '"') }
function Get-Ears { @(Get-Process python -ErrorAction SilentlyContinue | Where-Object Path -eq "$app\ears\python.exe") }
# Afterwards both are gone, or it stops here: a file in use cannot be replaced, and an old bar with new helpers is no version at all.
function Stop-Bar([int]$tries = 60) {
    if (Get-Bars | Where-Object Path -eq $exe) { $script:was = $true; Run-Smooth $exe '--quit' }
    # The helper that listens goes with it, a moment later.
    foreach ($i in 1..$tries) {
        if (-not (Get-Bars | Where-Object Path -eq $exe) -and -not (Get-Ears)) { return }
        Start-Sleep -Milliseconds 250
    }
    Stop-Here 'the bar that is there does not end. Right click on it, Quit, wait a few seconds and start this again. If that does not help, restart the laptop first.'
}

# ---- an update: what is there is kept until the new version runs

# '' if nothing is installed, or if the very first run of a setup has not come to its end. The first version left no number.
function Get-Installed {
    if (-not ((Has-Note 'hey gemini') -and (Test-Path -LiteralPath $exe)) -or (Has-Note 'not finished')) { return '' }
    $l = @([IO.File]::ReadAllLines($notes) -match '^version \d+(\.\d+)+$')
    if ($l) { $l[-1].Substring(8) } else { '1.0' }
}
function Set-Version {
    $l = @([IO.File]::ReadAllLines($notes) | Where-Object { $_ -notmatch '^version |^not finished$' }) + "version $version"
    [IO.File]::WriteAllLines("$notes.new", [string[]]$l)
    Move-Item -LiteralPath "$notes.new" $notes -Force
}
# Each file an update replaces, and the name it has while it is kept. "config.toml" is among them: the settings are written too.
function Get-Kept {
    $all = [ordered]@{ 'config.toml' = $config }
    foreach ($f in 'smooth.exe', 'ears.py', 'speak.py', 'ears.txt') { $all[$f] = Join-Path $app $f }
    foreach ($f in Get-ChildItem -LiteralPath "$app\wake" -Filter '*.npz' -File -ErrorAction SilentlyContinue) { $all["wake-$($f.Name)"] = $f.FullName }
    foreach ($f in 'remove.ps1', 'Remove Hey Gemini.cmd', 'bring-taskbar-back.ps1', 'Bring my taskbar back.cmd', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'OUR-CHANGES.md') { $all[$f] = Join-Path $own $f }
    $all
}
function Save-Old {
    # From a run that was cut off, by the battery for example. That is the old version; what stands in its place now may be half a new one.
    if (Test-Path -LiteralPath "$kept\complete.txt") { $script:swap = $true; return }
    if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force }
    New-Item -ItemType Directory -Force $kept | Out-Null
    $all = Get-Kept
    $lines = foreach ($f in $all.Keys) {
        if (-not (Test-Path -LiteralPath $all[$f])) { continue }
        Copy-Item -LiteralPath $all[$f] (Join-Path $kept $f)
        if ((Get-FileHash -LiteralPath (Join-Path $kept $f)).Hash -ne (Get-FileHash -LiteralPath $all[$f]).Hash) { Stop-Here "$f of the old version could not be kept. Nothing was replaced." }
        "$f|$($all[$f])"
    }
    # Written last. Without it nothing is put back from here.
    [IO.File]::WriteAllLines("$kept\complete.txt", [string[]]$lines)
    $script:swap = $true
}
# True if every file of the old version stands where it was.
function Restore-Old {
    $good = $true
    foreach ($l in [IO.File]::ReadAllLines("$kept\complete.txt")) {
        $f, $to = $l -split '\|', 2
        $from = Join-Path $kept $f
        foreach ($i in 1..5) {
            try { Copy-Item -LiteralPath $from $to -Force; if ((Get-FileHash -LiteralPath $from).Hash -eq (Get-FileHash -LiteralPath $to).Hash) { break } } catch { }
            Start-Sleep -Milliseconds 500
        }
        if (-not (Test-Path -LiteralPath $to) -or (Get-FileHash -LiteralPath $from).Hash -ne (Get-FileHash -LiteralPath $to).Hash) { $good = $false }
    }
    $good
}
function Remove-Kept { $script:swap = $false; if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force -ErrorAction SilentlyContinue } }
# Whether the bar and its guard are both there.
function Wait-Bar([int]$tries = 60) {
    foreach ($i in 1..$tries) { if (@(Get-Bars | Where-Object Path -eq $exe).Count -ge 2) { return $true }; Start-Sleep -Milliseconds 500 }
    $false
}
function Invoke-Rescue([string]$script) { & $script }
# After a step that failed: the old version again if it was being replaced, and in any case a bar or the taskbar of Windows.
function Undo-Update {
    $back = $true
    # Once the new bar has been started, only this tells that one belongs there.
    $needed = $script:was -or $script:swap
    if ($script:swap) {
        try { Stop-Bar } catch { Say '  The new bar did not end by itself.' }
        $back = Restore-Old
        if ($back) { Remove-Kept; Say "Version $($script:old) was put back, with the settings it had." }
        else { Write-Host "Not every file of version $($script:old) could be put back. They are kept in $kept. Start this installer again: it goes on from there." -ForegroundColor Red }
    }
    if ($back -and $needed -and (Test-Path -LiteralPath $exe)) {
        if (-not (Get-Bars | Where-Object Path -eq $exe)) { Start-Bar }
        if (Wait-Bar) { Say 'The bar that was there before runs again.'; return }
    }
    if (-not $needed) { return }
    $rescue = @($here, $own | ForEach-Object { Join-Path $_ 'bring-taskbar-back.ps1' } | Where-Object { Test-Path -LiteralPath $_ })[0]
    if ($rescue) { Invoke-Rescue $rescue | ForEach-Object { Say "$_" } }
}

# ---- what this folder has to hold

function Read-Sums {
    $list = Join-Path $here 'SHA256SUMS.txt'
    if (-not (Test-Path -LiteralPath $list)) { Stop-Here 'SHA256SUMS.txt is not here. Extract the whole zip file first, then start the installer from the extracted folder.' }
    $sums = @{}
    foreach ($l in [IO.File]::ReadAllLines($list)) {
        if ($l -match '^([0-9a-fA-F]{64})  (.+)$') {
            $f = $Matches[2]
            if ($f -match '(^|/)\.\.(/|$)|^/|:|\\') { Stop-Here "SHA256SUMS.txt names a file outside this folder: $f" }
            $sums[$f] = $Matches[1]
        }
    }
    $sums
}
function Test-Package {
    $sums = Read-Sums
    $must = @('smooth.exe', 'ears.py', 'speak.py', 'helper.py', 'settings.py', 'requirements.txt', 'setup.ps1', 'remove.ps1', 'Remove Hey Gemini.cmd',
        'bring-taskbar-back.ps1', 'Bring my taskbar back.cmd', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'OUR-CHANGES.md', 'check-gemini.exe', 'Check Gemini.cmd')
    foreach ($f in $must) { if (-not $sums.ContainsKey($f)) { Stop-Here "$f is not in SHA256SUMS.txt: this package is not complete." } }
    if (-not ($sums.Keys | Where-Object { $_ -like 'wake/hey_*.npz' })) { Stop-Here 'The file for the name "Hey Gemini" is not in this package.' }
    foreach ($f in $sums.Keys) {
        $p = Join-Path $here $f
        if (-not (Test-Path -LiteralPath $p)) { Stop-Here "$f is missing. Extract the whole zip file again." }
        if ((Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash -ne $sums[$f]) { Stop-Here "$f is not the file it should be (its checksum is different). Download the zip file again. Do not use this one." }
    }
    $sums
}

# ---- what the laptop has already

function Test-Laptop {
    $os = Get-CimInstance Win32_OperatingSystem
    if ([int]$os.BuildNumber -lt 22000) { Refuse 'this needs Windows 11.' } else { Say "  Windows 11, build $($os.BuildNumber): good" }
    # 9 is x64. On a laptop with an ARM processor the parts for speech are not made to run.
    if (-not [Environment]::Is64BitOperatingSystem -or @(Get-CimInstance Win32_Processor)[0].Architecture -ne 9) { Refuse 'this needs a 64 bit processor of Intel or AMD.' } else { Say '  64 bit processor: good' }
    $free = (New-Object IO.DriveInfo ($env:LOCALAPPDATA.Substring(0, 1))).AvailableFreeSpace
    $text = '{0:N1} GB free on {1}:' -f ($free / 1GB), $env:LOCALAPPDATA.Substring(0, 1)
    # Of an update nearly everything is here already.
    $least = if ($script:old -and (Test-Packages)) { 1GB } else { $needs }
    if ($free -lt $least) { Refuse ("$text, and this needs {0:N0} GB while it installs." -f ($least / 1GB)) } else { Say "  ${text} good" }
    # Smart App Control of Windows blocks every program without a paid signature, and has no exception for one of them.
    $sac = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState
    if ($sac -eq 1) { Refuse 'Smart App Control is on. It blocks programs that are not signed, and this one is not. Please leave that protection on: this program is then not for this laptop.' }
    $all = Get-Bars
    if ($all | Where-Object { $_.Path -ne $exe }) { Refuse 'another copy of Smooth is running. Quit it first (right click on the bar, Quit).' }
    elseif ((Test-Path -LiteralPath $exe) -and -not (Has-Note 'hey gemini')) { Refuse "there is a Smooth in $app already that did not come from this package. Remove it first in Windows, Settings, Apps, Installed apps." }
    else { Say '  no other Smooth: good' }
}
function Find-Python {
    $places = @(foreach ($k in 'HKCU:\Software\Python\PythonCore\3.12\InstallPath', 'HKLM:\Software\Python\PythonCore\3.12\InstallPath') {
        (Get-ItemProperty $k -ErrorAction SilentlyContinue).'(default)'
    }) + (Join-Path $env:LOCALAPPDATA 'Programs\Python\Python312')
    foreach ($d in $places) {
        if (-not $d) { continue }
        $d = $d.TrimEnd('\')
        # The one from the Microsoft Store cannot be copied.
        if ($d -like '*\WindowsApps\*' -or ($five + 'DLLs', 'Lib' | Where-Object { -not (Test-Path -LiteralPath (Join-Path $d $_)) })) { continue }
        $v = & "$d\python.exe" -I -c 'import sys, sysconfig; print(sys.version_info[0], sys.version_info[1], sysconfig.get_platform())'
        if ($v -eq '3 12 win-amd64') { return $d }
    }
}
function Find-Agy {
    $p = Join-Path $env:LOCALAPPDATA 'agy\bin\agy.exe'
    if (Test-Path -LiteralPath $p) { return $p }
    $c = Get-Command agy.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { $c.Source }
}
# Whether somebody is signed in: only the number counts. What it writes may hold an e-mail address, so it is thrown away.
function Test-Login([string]$agy) {
    $ErrorActionPreference = 'Continue'
    & $agy login --status 2>&1 | Out-Null
    $LASTEXITCODE -eq 0
}
# Not with -Wait: that would also wait for the browser it opens, until every window of it is closed.
function Invoke-Login([string]$agy) {
    $p = Start-Process $agy 'login' -NoNewWindow -PassThru
    $null = $p.Handle
    $p.WaitForExit()
}
# Two files of Microsoft that the packages for speech need, and at least as new as these packages were made for.
function Test-Runtime {
    foreach ($f in 'msvcp140.dll', 'msvcp140_1.dll') {
        $p = Join-Path $env:SystemRoot "System32\$f"
        if (-not (Test-Path -LiteralPath $p)) { return $false }
        $v = (Get-Item -LiteralPath $p).VersionInfo
        if ($v.FileMajorPart -lt 14 -or ($v.FileMajorPart -eq 14 -and $v.FileMinorPart -lt 40)) { return $false }
    }
    $true
}
function Get-Mark { (Get-FileHash -LiteralPath (Join-Path $here 'requirements.txt') -Algorithm SHA256).Hash }
function Test-Packages { (Test-Path -LiteralPath $packages) -and (Has-Note "packages $(Get-Mark)") }
# Whether they really load in the Python of the bar, the one for the voice too. The microphone stays closed.
function Test-Loading {
    $ErrorActionPreference = 'Continue'
    & "$app\ears\python.exe" -X utf8 (Join-Path $here 'helper.py') check 2>&1 | Out-Null
    $LASTEXITCODE -eq 0
}
# The speech models that are missing. Only an install from before can tell; $null means that nobody knows yet.
function Get-MissingModels {
    if (-not (Test-Packages) -or -not (Test-Path -LiteralPath "$app\ears\python.exe")) { return $null }
    $ErrorActionPreference = 'Continue'
    $l = @(& "$app\ears\python.exe" -X utf8 (Join-Path $here 'helper.py') look (Join-Path $here 'ears.py') 2>$null | Where-Object { $_ -match '^(base|small)$' })
    if ($LASTEXITCODE -ne 0) { return $null }
    , $l
}

function Test-Sound([string]$name) {
    $p = Join-Path "$app\wake" $name
    (Test-Path -LiteralPath $p) -and (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash -eq $sound[$name]
}
function Get-Sound {
    New-Item -ItemType Directory -Force "$app\wake" | Out-Null
    foreach ($name in $sound.Keys) {
        if (Test-Sound $name) { Say "  $name is here already"; continue }
        $to = Join-Path "$app\wake" $name
        $part = "$to.part"
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
            $ProgressPreference = 'SilentlyContinue'
            Invoke-WebRequest -UseBasicParsing -Uri ($from + $name) -OutFile $part
        } catch { Stop-Here "$name could not be fetched. Is the internet there? ($($_.Exception.Message))" }
        if ((Get-FileHash -LiteralPath $part -Algorithm SHA256).Hash -ne $sound[$name]) {
            Remove-Item -LiteralPath $part -Force
            Stop-Here "$name is not the file it should be (its checksum is different). It was thrown away."
        }
        Move-Item -LiteralPath $part $to -Force
        Add-Note "wake/$name"
        Say "  $name is here now"
    }
}

# ---- the work

# The helper that listens gets a Python of its own to start from: Windows remembers by the path of a program who has the
# microphone. These are unchanged copies of five signed files. python312._pth says where the rest is, and that nothing else
# of the laptop is looked at.
function Copy-Python([string]$from, [string]$libraries) {
    $to = Join-Path $app 'ears'
    New-Item -ItemType Directory -Force $to | Out-Null
    foreach ($f in $five) {
        $new = Join-Path $to $f
        if (-not (Test-Path -LiteralPath $new) -or (Get-FileHash -LiteralPath $new).Hash -ne (Get-FileHash -LiteralPath "$from\$f").Hash) { Copy-Item -LiteralPath "$from\$f" $new -Force }
    }
    [IO.File]::WriteAllLines((Join-Path $to 'python312._pth'), [string[]]@("$from\DLLs", "$from\Lib", $libraries))
    Join-Path $to 'python.exe'
}
function Get-PipCall([string]$python, [string]$to) {
    # A Python without pip still has the one it came with, packed.
    & $python -I -c 'import importlib.util, sys; sys.exit(importlib.util.find_spec(sys.argv[1]) is None)' pip
    if ($LASTEXITCODE -eq 0) { $pip = '-I', '-m', 'pip' }
    else {
        $wheel = Get-ChildItem (Join-Path (Split-Path $python) 'Lib\ensurepip\_bundled\pip-*.whl') -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $wheel) { Stop-Here 'this Python has no pip.' }
        $pip = , "$($wheel.FullName)\pip"
    }
    # Only the files that are named, only with the checksums that are written down, only ready-made ones: nothing of a
    # package runs while it is put there.
    $pip + 'install', '--isolated', '--no-input', '--disable-pip-version-check', '--no-warn-script-location', '--no-cache-dir', '--no-deps', '--require-hashes',
        '--only-binary', ':all:', '--index-url', 'https://pypi.org/simple', '--target', $to, '-r', (Join-Path $here 'requirements.txt')
}
function Install-Packages([string]$from) {
    $new = "$packages.new"
    if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force }
    Run-Tool 'Fetching the packages' "$from\python.exe" (Get-PipCall "$from\python.exe" $new)
    # First tried where they are, and only then put in the place of the ones from before.
    $python = Copy-Python $from $new
    try { Run-Tool 'Loading the packages' $python @('-X', 'utf8', (Join-Path $here 'helper.py'), 'check') }
    catch { if (Test-Path -LiteralPath $packages) { $null = Copy-Python $from $packages }; throw }
    if (Test-Path -LiteralPath $packages) { Remove-Item -LiteralPath $packages -Recurse -Force }
    Move-Item -LiteralPath $new $packages
    $null = Copy-Python $from $packages
    Add-Note "packages $(Get-Mark)"
}
function Copy-Program($sums) {
    New-Item -ItemType Directory -Force $app, "$app\wake", $own | Out-Null
    $jobs = @{}
    foreach ($f in 'ears.py', 'speak.py') { $jobs[$f] = Join-Path $app $f }
    foreach ($f in $sums.Keys | Where-Object { $_ -like 'wake/*' }) { $jobs[$f] = Join-Path $app $f }
    foreach ($f in 'remove.ps1', 'Remove Hey Gemini.cmd', 'bring-taskbar-back.ps1', 'Bring my taskbar back.cmd', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'OUR-CHANGES.md') { $jobs[$f] = Join-Path $own $f }
    foreach ($f in $jobs.Keys) {
        Copy-Item -LiteralPath (Join-Path $here $f) $jobs[$f] -Force
        if ((Get-FileHash -LiteralPath $jobs[$f] -Algorithm SHA256).Hash -ne $sums[$f]) { Stop-Here "$f was not copied the way it is." }
        if ($f -like 'wake/*') { Add-Note $f }
    }
    # Two lines: where Python is, and where the files for the name are. A third one would be for a graphics card. Without
    # it the processor reads what was said. Whoever has added one keeps it.
    $more = @(); if (Test-Path -LiteralPath "$app\ears.txt") { $more = @([IO.File]::ReadAllLines("$app\ears.txt") | Select-Object -Skip 2) }
    [IO.File]::WriteAllLines("$app\ears.txt", [string[]](@("$app\ears\python.exe", "$app\wake") + $more))
}
# Whether an earlier run has written the settings, and they are still there. "Installed apps" can delete them and not the note.
function Test-Settled { (Has-Note 'settings') -and (Test-Path -LiteralPath $config) }
# Whether Gemini is on in the settings that are there, before anything is written.
function Test-GeminiOn([string]$file) {
    if (-not (Test-Path -LiteralPath $file)) { return $false }
    $in = ''
    foreach ($l in [IO.File]::ReadAllLines($file)) {
        if ($l -match '^\s*\[\s*([^\]]+?)\s*\]') { $in = $Matches[1] }
        elseif ($in -eq 'ai' -and $l -match '^\s*brain\s*=\s*(true|false)\b') { return $Matches[1] -eq 'true' }
    }
    $false
}
# It leaves Gemini off. Only the check at the end switches it on.
function Write-Settings([string]$from, [string]$name, [bool]$first) {
    $say = @('-I', '-X', 'utf8', (Join-Path $here 'settings.py'), $config)
    if ($first) { $say += 'first' }
    $env:HEYGEMINI_NAME = $name
    try { Run-Tool 'Writing the settings' "$from\python.exe" $say } finally { Remove-Item Env:HEYGEMINI_NAME -ErrorAction SilentlyContinue }
    Add-Note 'settings'
}
# The entry in "Installed apps" takes everything away, also when the extracted folder is gone.
function Set-Entry {
    $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $off = '"{0}" -NoProfile -ExecutionPolicy Bypass -File "{1}" -FromApps' -f $ps, (Join-Path $own 'remove.ps1')
    Set-ItemProperty -LiteralPath "$reg\Uninstall\Smooth" -Name DisplayName -Value 'Smooth Voice Helper'
    Set-ItemProperty -LiteralPath "$reg\Uninstall\Smooth" -Name UninstallString -Value $off
}

# ---- Gemini: checked first, switched on only after that

# 0: every line is PASS. 1: a line is FAIL. 2: it could not be tried.
function Get-CheckResult {
    $lines = @()
    try { & (Join-Path $here 'check-gemini.exe') | ForEach-Object { $lines += "$_"; Say "$_" } } catch { Say "  $($_.Exception.Message)"; return 2 }
    $code = $LASTEXITCODE
    if ($code -eq 1 -or ($lines -match '^\s*FAIL')) { return 1 }
    # The number alone is not enough: its last words have to say it too.
    if ($code -eq 0 -and ($lines -match 'every line is PASS') -and -not ($lines -match '^\s*NOT TRIED')) { return 0 }
    2
}
# The bar reads its settings when it starts, so it is stopped around the change.
function Set-Gemini([string]$from, [string]$how) {
    $ran = [bool](Get-Bars | Where-Object Path -eq $exe)
    Stop-Bar
    Run-Tool 'Writing the settings' "$from\python.exe" @('-I', '-X', 'utf8', (Join-Path $here 'settings.py'), $config, 'gemini', $how)
    if ($ran -or $how -eq 'on') { Start-Bar }
    $script:was = $false
}
# "-Again": not part of an install, so Gemini may be on from before, and a FAIL has to switch it off.
function Test-Gemini([string]$from, [switch]$Again) {
    Say '  A few made-up sentences go to Google for this check. It can take some minutes.'
    $r = Get-CheckResult
    # An install that is started again tries it again. Whoever has switched Gemini off after it had passed is left alone.
    if (-not $Again -and $r -ne 0) { Add-Note 'gemini waits' }
    if ($r -eq 0) {
        Set-Gemini $from 'on'
        Remove-Note 'gemini waits'
        Write-Host '  Every line is PASS: Gemini is switched on.' -ForegroundColor Green
    } elseif ($r -eq 1) {
        if ($Again) {
            try { Set-Gemini $from 'off' } catch {
                Write-Host '  Gemini is STILL ON: the settings could not be changed. Switch it off now: right click the bar, Settings,' -ForegroundColor Red
                Write-Host '  AI limits, "Let Gemini help with what this laptop does not understand".' -ForegroundColor Red
                throw
            }
        }
        Write-Host '  Gemini is switched off: a line above begins with FAIL. Send a photo of this window.' -ForegroundColor Yellow
        Say '  The bar works without it. You can start "Check Gemini" in the extracted folder again later.'
    } else {
        if ($Again) { Write-Host '  It could not be tried (see above). Nothing was changed.' -ForegroundColor Yellow }
        elseif ($script:on) { Write-Host '  Gemini was on before and is OFF now: this version could not be checked with it (see above). The bar works without it.' -ForegroundColor Yellow }
        else { Write-Host '  Gemini is not switched on: it could not be tried (see above). The bar works without it.' -ForegroundColor Yellow }
        Say '  Start "Check Gemini" in the extracted folder again later. Not signed in? Start "Install Hey Gemini" again first.'
    }
}
function Invoke-Check {
    Say 'Smooth Voice Helper, check of Gemini'
    if (-not ((Has-Note 'hey gemini') -and (Test-Path -LiteralPath $config) -and (Test-Path -LiteralPath $exe))) { Stop-Here 'it is not installed yet. Start "Install Hey Gemini" first.' }
    $null = Test-Package
    Test-Gemini (Join-Path $app 'ears') -Again
}
function Add-Shortcut([string]$name, [string]$target, [string]$say, [string]$icon, [string]$about) {
    $file = Join-Path $desk "$name.lnk"
    try {
        $sh = New-Object -ComObject WScript.Shell
        $l = $sh.CreateShortcut($file)
        $l.TargetPath = $target; $l.Arguments = $say; $l.IconLocation = $icon; $l.Description = $about
        $l.Save()
        if ($sh.CreateShortcut($file).TargetPath -ne $target) { throw 'the path came out differently' }
        $script:icons += $name
    } catch {
        # A user name in letters that this old part of Windows does not know. Everything works without the icon.
        Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
        Say "  The icon `"$name`" could not be put on the Desktop."
    }
}
# How to get out of it, in words that are true where it runs.
function Get-WayOff { if ($script:icons -contains 'Hey Gemini on - off') { '"Hey Gemini on - off" on the Desktop' } else { 'right click on the bar, Quit' } }
function Get-WayBack { if ($script:icons -contains 'Bring my taskbar back') { '"Bring my taskbar back" on the Desktop' } else { "`"Bring my taskbar back.cmd`" in $own" } }
function Ask-Update([string[]]$downloads) {
    Say ''
    if ($script:old -eq $version) { Say "Version $version is here already. This puts it in place again." }
    else { Say "You have version $($script:old). This makes version $version of it." }
    Say ''
    Say 'What stays: your settings, your name, to-dos, notes, reminders, what you told it to remember, and your Google login.'
    Say ''
    Say 'It will download:'
    foreach ($d in $downloads) { Say "  - $d" }
    if (-not $downloads) { Say '  nothing, everything is here already' }
    Say ''
    Say 'What happens now:'
    Say '  - The bar closes for a minute or two and the taskbar of Windows is back in that time. Then the new bar starts.'
    Say '  - If a step fails, the version you have now is put back.'
    if ($script:want) { Say '  - At the end the check asks Gemini a few made-up sentences. Gemini is off until every line is PASS.' }
    else { Say '  - Gemini is off in your settings and stays off. "Check Gemini" in this folder switches it on later.' }
    if ($script:old -ne $version) {
        Say ''
        if ($script:old -eq '1.0') {
            Say 'What came with 1.1:'
            Say '  - The voice is a new one, unless you had chosen one yourself. What you TYPED is answered aloud too, so that answer'
            Say '    also goes to the speech service of Microsoft. "Answer out loud" in the settings switches it off.'
            Say '  - It can close programs, lock, sleep, restart and shut down. After "Hey Gemini" that waits for Enter or a click.'
            Say '  - If you typed or clicked and ask about the weather or the sun, Gemini is told the town you chose and its weather. If'
            Say '    a job failed, Gemini may be asked again, with what failed.'
            Say '  - What did not work is listed in a file on your laptop. It is sent nowhere, and the settings can switch it off.'
            Say ''
        }
        Say 'What is new in 1.2 (README.md and OUR-CHANGES.md say the rest):'
        Say '  - New looks. Yours stays as it is: they are choices in the settings.'
        Say '  - Three new switches, all OFF until you want them: your plan from the Pulse planner on this laptop, one WhatsApp'
        Say '    message to one person, and work inside a program. The last two show each step first and wait for Enter or a click.'
        Say '  - Only if you switch on work inside a program: the text that stands in that window goes to Gemini while it works.'
    }
    if ($DryRun) { return }
    Say ''
    if ((Read-Host 'Type yes and press Enter to go on, or just press Enter to stop') -notmatch '^\s*(y|yes)\s*$') { Say 'Nothing was changed.'; exit 0 }
}
function Ask-Once([string[]]$downloads) {
    Say ''
    Say 'This installs Smooth Voice Helper: a bar that takes the place of the Windows taskbar and the Start menu, and that listens'
    Say 'for "Hey Gemini". It works with Gemini, with your own Google login. It is not made by Google.'
    Say ''
    Say 'It will download:'
    foreach ($d in $downloads) { Say "  - $d" }
    if (-not $downloads) { Say '  nothing, everything is here already' }
    Say ''
    Say 'It will change on your laptop:'
    Say '  - The Windows taskbar is hidden while the bar runs. The Windows key, Alt+Tab, Win+V and the media keys go to the bar.'
    Say '  - The bar starts with Windows. Two icons on the Desktop: one to switch it off and on, one to bring the taskbar back.'
    Say '  - The microphone is open all the time while it waits for "Hey Gemini". The sound stays on your laptop and is not kept.'
    Say '  - It listens to everybody, not only to you. Anybody in the room, or a video, can make it do what README.md lists.'
    Say '  - Sending a WhatsApp message and working inside a program are OFF. If you switch them on in the settings, each step'
    Say '    is shown first and waits for Enter or a click. A spoken yes does not count.'
    Say '  - While it runs it sees every key (Alt+Tab and the Windows key need that; keys are not written down), reads your'
    Say '    notifications, remembers what you copy, and counts how long you use each program. That stays on your laptop.'
    Say '  - At the end a check asks Gemini a few made-up sentences. Only if every line is PASS, Gemini is switched on. Then a'
    Say '    sentence after "Hey Gemini" that it cannot do itself goes to Google, with the time and the names of programs that fit'
    Say '    it. If you typed it, clicked first or pressed Enter: also up to three sentences before it, the programs that are open'
    Say '    and what you told it to remember. It sometimes wakes up by mistake, so a sentence said in the room may go to Google'
    Say '    too. To switch this off: right click the bar, Settings, AI limits,'
    Say '    "Let Gemini help with what this laptop does not understand".'
    Say '  - What it says out loud is made by a speech service of Microsoft, so that sentence goes there. Each time it starts, the'
    Say '    greeting with your first name can go there too.'
    Say '  "Remove Hey Gemini" takes the bar away again. Python, the Visual C++ runtime, the Antigravity CLI, and your own'
    Say '  settings and notes stay.'
    if ($DryRun) { return }
    Say ''
    if ((Read-Host 'Type yes and press Enter to go on, or just press Enter to stop') -notmatch '^\s*(y|yes)\s*$') { Say 'Nothing was changed.'; exit 0 }
}

function Main {
    Say 'Smooth Voice Helper, setup'
    if ($DryRun) { Write-Host 'DRY RUN: it only looks. Nothing is changed, downloaded or started.' -ForegroundColor Yellow }

    Step 'Looking at this laptop'
    $script:old = Get-Installed
    if ($script:old) {
        Say "  Version $($script:old) is here."
        # A run that was cut off after the old version was kept: that one still tells whether Gemini was on.
        $file = $config; if (Test-Path -LiteralPath "$kept\complete.txt") { $file = Join-Path $kept 'config.toml' }
        $script:on = Test-GeminiOn $file
        $script:want = $script:on -or (Has-Note 'gemini waits') -or -not (Test-Settled)
    }
    Test-Laptop
    $python = Find-Python
    $agy = Find-Agy
    $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
    $runtime = Test-Runtime
    $settled = Test-Settled

    Step 'Checking the files of this package'
    $sums = @{}
    if ($DryRun) { try { $sums = Test-Package; Say "  $($sums.Count) files, all of them as they should be" } catch { Refuse $_.Exception.Message } }
    else { $sums = Test-Package; Say "  $($sums.Count) files, all of them as they should be" }

    $list = @()
    if (-not $runtime) { $list += 'Microsoft Visual C++ runtime (about 25 MB), from Microsoft. Windows asks for an administrator for this one part. Your yes accepts its licence terms.' }
    if (-not $python) { $list += 'Python 3.12 (about 27 MB), from python.org, for you only. Your yes accepts its licence terms.' }
    if (-not (Test-Packages)) { $list += 'the packages for listening and speaking (about 85 MB), from pypi.org' }
    $missing = Get-MissingModels
    if ($null -eq $missing) { $list += 'two speech models, "base" and "small" (about 635 MB), from huggingface.co, if they are not here yet' }
    elseif (@($missing).Count) { $list += "speech models ($(@($missing) -join ', ')), up to 635 MB, from huggingface.co" }
    if (@($sound.Keys | Where-Object { -not (Test-Sound $_) }).Count) { $list += 'two small files that listen for the name (about 2.5 MB), from github.com/dscripka/openWakeWord' }
    if (-not $agy) { $list += 'the Antigravity CLI of Google (about 335 MB), with the installer of Google, from antigravity.google' }
    if ((-not $runtime -or -not $python) -and -not $winget) {
        Refuse 'winget is missing, the installer of Windows. Get "App Installer" from the Microsoft Store, or install Python 3.12 (64 bit) from python.org yourself, and start this again.'
    }
    if ($script:old) { Ask-Update $list } else { Ask-Once $list }
    $name = ''
    if (-not $settled -and -not $DryRun) { $name = Read-Host 'What is your first name? The bar greets you with it' }
    if (-not $DryRun) { Add-Note 'hey gemini'; if (-not $script:old) { Add-Note 'not finished' } }

    Step 'Python'
    if (-not $runtime) {
        Change 'install the Visual C++ runtime of Microsoft with winget (Windows asks for an administrator)' {
            & winget.exe install --id Microsoft.VCRedist.2015+.x64 -e --source winget --accept-package-agreements --accept-source-agreements | Out-Host
            if (-not (Test-Runtime)) { Stop-Here 'the Visual C++ runtime of Microsoft is not there. If Windows says that a restart is needed, restart and start this again.' }
        }
    }
    if ($python) { Say "  Python 3.12 is here already: $python. It is used as it is, and nothing is added to it." }
    else {
        Change 'install Python 3.12 for you only, with winget' {
            # Without the parts that would change something for other programs: the path, the files that open with it, the launcher.
            $how = '/quiet InstallAllUsers=0 InstallLauncherAllUsers=0 Include_launcher=0 PrependPath=0 AssociateFiles=0 Shortcuts=0 Include_test=0 Include_doc=0'
            & winget.exe install --id Python.Python.3.12 -e --source winget --scope user --architecture x64 --accept-package-agreements --accept-source-agreements --override $how | Out-Host
        }
        if (-not $DryRun) {
            $python = Find-Python
            if (-not $python) { Stop-Here 'Python 3.12 (64 bit) is not there after its installer has run.' }
            Say "  Python is in $python"
        } else { $python = Join-Path $env:LOCALAPPDATA 'Programs\Python\Python312' }
    }

    Step 'The packages for listening and speaking'
    $load = Test-Packages
    if ($load -and -not $DryRun) {
        $null = Copy-Python $python $packages
        if (-not (Test-Loading)) { Say '  They are here, but they do not load. They are fetched again.'; $load = $false }
    }
    if ($load) { Say '  They are here already.' }
    else {
        Change "fetch 37 packages into $packages, each compared with its checksum" { Stop-Bar; Install-Packages $python }
        if ($DryRun -and (Test-Path -LiteralPath "$python\python.exe")) {
            Say ('  with: "' + $python + '\python.exe" ' + ((Get-PipCall "$python\python.exe" $packages) -join ' '))
        }
    }

    Step 'The speech models'
    Change 'fetch the ones of "base" and "small" that are missing, and compare them with their checksums' {
        $ears = Copy-Python $python $packages
        # It speaks UTF-8. Else a user name in Arabic letters would be written down wrongly, and the remover would not find it.
        $enc = [Console]::OutputEncoding
        [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
        try {
            & $ears -X utf8 (Join-Path $here 'helper.py') models (Join-Path $here 'ears.py') | ForEach-Object {
                if ($_ -match '^new (\w+) (.+)$') { Add-Note "model $($Matches[2])"; Say "  fetching $($Matches[1]), this takes a few minutes" } else { Say "  $_" }
            }
        } finally { [Console]::OutputEncoding = $enc }
        if ($LASTEXITCODE -ne 0) { Stop-Here 'the speech models could not be fetched. Is the internet there? What was loaded so far is kept.' }
        Say '  Both are here.'
    }

    Change 'fetch the two files that listen for the name, and compare them with their checksums' { Get-Sound }

    Step 'The Antigravity CLI of Google, and your login'
    if ($agy) { Say "  It is here already: $agy" }
    else {
        Change 'run the installer of Google: irm https://antigravity.google/cli/install.ps1 | iex' {
            # In a PowerShell of its own, so that nothing in it can change this script.
            Run-Tool 'The installer of Google' (Join-Path $PSHOME 'powershell.exe') @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', 'irm https://antigravity.google/cli/install.ps1 | iex')
            Add-Note 'agy came with this setup'
        }
        if (-not $DryRun) {
            $agy = Find-Agy
            if (-not $agy) { Stop-Here 'the Antigravity CLI is not there after its installer has run.' }
        }
    }
    if ($DryRun) {
        Say '  would: ask "agy login --status", which ends with 0 if you are signed in'
        Say '  would: if you are not, run "agy login" for you to sign in with your own Google account in your own browser'
    } elseif (Test-Login $agy) { Say '  You are signed in.' }
    else {
        Say '  Now sign in with YOUR OWN Google account (the one with Google AI Pro). Your browser opens for it, or an address is'
        Say '  shown to open there. This setup sees neither your password nor your login.'
        Invoke-Login $agy
        if (Test-Login $agy) { Say '  You are signed in.' }
        else { Say '  You are not signed in yet. The bar is installed without Gemini; start this again later to sign in.' }
    }

    Step 'The program and its settings'
    if ($script:old) { Change "end the bar, and keep version $($script:old) in $kept until the new one runs" { Stop-Bar; Save-Old } }
    Change "copy the helpers and the files for the name to $app, and the remover to $own" {
        Stop-Bar
        Copy-Program $sums
        $null = Copy-Python $python $packages
    }
    if ($settled) { Change "write into ${config}: Gemini off until it is checked. Everything else in it stays" { Write-Settings $python '' $false } }
    else { Change "write into ${config}: `"Hey Gemini`" on, answers out loud on, your first name, Gemini itself still off" { Write-Settings $python $name $true } }

    Step 'Starting it'
    if (-not $DryRun) {
        Say '  Windows may warn you once more now, about smooth.exe: press "More info", then "Run anyway".'
        Say '  Its checksum was compared in step 2 and fits.'
    }
    Change 'smooth.exe --install: copies itself, starts with Windows, an entry in "Installed apps"' { Run-Smooth (Join-Path $here 'smooth.exe') '--install' }
    Change 'let that entry, "Smooth Voice Helper", start the remover' { Set-Entry }
    Change 'two icons on the Desktop: "Hey Gemini on - off" and "Bring my taskbar back"' {
        Add-Shortcut 'Hey Gemini on - off' $exe '--switch' "$exe,0" 'Back to the Windows taskbar, or back to the bar'
        Add-Shortcut 'Bring my taskbar back' (Join-Path $own 'Bring my taskbar back.cmd') '' "$env:SystemRoot\System32\imageres.dll,101" 'Only if the taskbar is ever missing'
    }
    Change 'start the bar once more, the way Windows will start it from now on' { Run-Smooth $exe '--quit'; Start-Bar; $script:was = $false }

    Step 'Looking at the result'
    if ($DryRun) {
        Say '  would: look whether the bar runs'
        if ($script:old) { Say '  would: put the old version back if it does not, else delete what was kept of it' }
        Step 'Checking Gemini'
        if (-not $script:want) { Say '  would: nothing. Gemini is off in the settings and stays off' }
        else { Say '  would: run check-gemini.exe and, only if every line is PASS, switch Gemini on and start the bar again' }
        Say ''; Write-Host 'DRY RUN finished. Nothing was changed.' -ForegroundColor Yellow; return
    }
    if (-not (Wait-Bar)) { Stop-Here ('the bar did not start. If Windows showed a warning, it waits for your answer. The Windows taskbar comes back with ' + (Get-WayBack) + '.') }
    Say '  The bar is running.'
    Remove-Kept
    Set-Version

    Step 'Checking Gemini'
    if (-not $script:want) { Say '  Gemini was off and stays off. "Check Gemini" in this folder checks it and switches it on.' }
    else { Test-Gemini $python }
    Say ''
    if ($script:old) { Write-Host "DONE. This is version $version now." -ForegroundColor Green }
    else { Write-Host 'DONE. Now say "Hey Gemini, open Spotify".' -ForegroundColor Green }
    Say "To switch it off: $(Get-WayOff). To remove it: `"Smooth Voice Helper`" in Installed apps, or `"Remove Hey Gemini`" in this folder."
}

function Invoke-Setup {
    try { if ($CheckGemini) { Invoke-Check } else { Main }; exit 0 }
    catch {
        Write-Host ''
        if ($CheckGemini) {
            Write-Host "STOPPED: $($_.Exception.Message)" -ForegroundColor Red
            if ($script:was -and (Test-Path -LiteralPath $exe) -and -not (Get-Bars | Where-Object Path -eq $exe)) { Start-Bar }
            exit 2
        }
        Write-Host "STOPPED at step $($script:step) of 10: $($_.Exception.Message)" -ForegroundColor Red
        if ($env:HEYGEMINI_TRACE) { Write-Host $_.ScriptStackTrace }
        try { Undo-Update } catch { Write-Host "The way back did not work either: $($_.Exception.Message) If the taskbar is missing: `"Bring my taskbar back`" in this folder." -ForegroundColor Red }
        if ($script:old) { Say 'Your settings, to-dos and notes were not lost. Start the installer again when the reason above is gone.' }
        else { Say 'Nothing is broken. What was done so far stays, and the installer goes on from there when you start it again.' }
        exit 1
    }
}

if ($Load) { return }
Invoke-Setup

# Installs 1.5.1, the last Icarus Vanilla+ Mod Manager, and lets it update itself to this version. On Windows.
# renamed.ps1 <setup file of 1.5.1> <test kit with this version and its setup file>
param($setup, $kit)
$ErrorActionPreference = "Stop"
$old, $new = "Icarus Vanilla+ Mod Manager", "Icarus Field Kit"
$menu, $desktop = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs", [Environment]::GetFolderPath("Desktop")
$entries = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall"
function Check($ok, $what) { if (-not $ok) { throw "Failed: $what" }; Write-Host "ok: $what" }
function Wait-For($seconds, $until) { for ($i = 0; $i -lt $seconds * 2 -and -not (& $until); $i++) { Start-Sleep -Milliseconds 500 } }

$kit = (Resolve-Path $kit).Path
$version = [regex]::Match((git show HEAD:Cargo.toml | Out-String), '(?m)^version = "(.*)"').Groups[1].Value
Start-Process (Resolve-Path $setup) "/S" -Wait
Check (Test-Path "$env:LOCALAPPDATA\$old\$old.exe") "1.5.1 is installed"
Remove-Item "$desktop\$old.lnk" -ErrorAction SilentlyContinue # as for a player who didn't want one

Start-Process "$env:LOCALAPPDATA\$old\$old.exe" "--test `"$kit`""
$exe = "$env:LOCALAPPDATA\$new\$new.exe"
Wait-For 120 { (Get-Process $new -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) -and -not (Test-Path "$env:LOCALAPPDATA\$old") }
Get-Process *Icarus* | Select-Object Id, Path | Format-Table | Out-String -Width 200 | Write-Host
Check (Get-Process $new -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) "the app is open again, under its new name"
Check ((Get-CimInstance Win32_Process -Filter "Name = '$new.exe'").CommandLine -like "*--test*$kit*--updated*") "it was started the same way"
Check ((Get-ItemProperty "$entries\$new").DisplayVersion -eq $version) "Windows lists $new $version"
Check (Test-Path "$menu\$new.lnk") "the new name is in the Start menu"
Check (-not (Test-Path "$env:LOCALAPPDATA\$old")) "the old folder is gone"
Check (-not (Test-Path "$entries\$old")) "the old name is gone from Windows' list"
Check (-not (Test-Path "$menu\$old.lnk")) "the old name is gone from the Start menu"
Check (-not (Get-ChildItem $desktop -Filter "Icarus*.lnk")) "no shortcut was added to the desktop"

Start-Process "$env:LOCALAPPDATA\$new\uninstall.exe" "/S" -Wait

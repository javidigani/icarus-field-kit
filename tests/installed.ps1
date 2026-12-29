# Installs the app as a player would, drives it with window.js, and uninstalls it. On Windows.
# installed.ps1 <setup.exe> <test kit> <folder for screenshots> <version it updates itself to>
param($setup, $kit, $shots, $newer)
$ErrorActionPreference = "Stop"
$name = "Icarus Vanilla+ Mod Manager"
$dir = "$env:LOCALAPPDATA\$name"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$name.lnk"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
function Check($ok, $what) { if (-not $ok) { throw "Failed: $what" }; Write-Host "ok: $what" }

$version = [regex]::Match((git show HEAD:Cargo.toml | Out-String), '(?m)^version = "(.*)"').Groups[1].Value
$run = Start-Process (Resolve-Path $setup) "/S" -PassThru -Wait
Check ($run.ExitCode -eq 0) "the setup file runs"
Check (Test-Path $link) "the app is in the Start menu"
Check ((New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq "$dir\$name.exe") "the Start menu opens the installed app"
Check ((Get-ItemProperty $entry).DisplayVersion -eq $version) "Windows lists version $version"

node "$PSScriptRoot/window.js" $kit $shots --app "$dir\$name.exe" $newer
Check ($LASTEXITCODE -eq 0) "the installed app works and updates itself"
Check ((Get-ItemProperty $entry).DisplayVersion -eq $newer) "Windows lists version $newer after the update"

# The app is still open here, as it may be for a player.
Start-Process "$dir\uninstall.exe" "/S" -Wait
for ($i = 0; $i -lt 60 -and ((Test-Path $dir) -or (Test-Path $entry)); $i++) { Start-Sleep -Milliseconds 500 }
if (Test-Path $dir) { Get-ChildItem $dir | Out-Host }
Check (-not (Test-Path $dir)) "uninstalling removes the app's folder"
Check (-not (Test-Path $link)) "uninstalling removes it from the Start menu"
Check (-not (Test-Path $entry)) "uninstalling removes it from Windows' list"

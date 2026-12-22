# Can a program type and save with the keyboard on this machine? Uses no Tandem code.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This types into the window in front. It only runs on a GitHub machine.' }

Add-Type -AssemblyName System.Windows.Forms
$shell = New-Object -ComObject WScript.Shell
$path = Join-Path $env:RUNNER_TEMP 'tandem-test.txt'

function Send-Keys([string]$window, [string]$keys) {
    foreach ($try in 1..20) {
        if ($shell.AppActivate($window)) {
            Start-Sleep -Milliseconds 500
            [System.Windows.Forms.SendKeys]::SendWait($keys)
            return
        }
        Start-Sleep -Milliseconds 500
    }
    throw "No window called $window"
}

Start-Process notepad
Send-Keys 'Notepad' 'buy milk'
Send-Keys 'Notepad' '^s'
Send-Keys 'Save As' "$path{ENTER}"

foreach ($try in 1..20) { if (Test-Path $path) { break }; Start-Sleep -Milliseconds 500 }
$saved = (Get-Content $path -Raw).Trim()
if ($saved -ne 'buy milk') { throw "Saved the wrong text: $saved" }
"Typed and saved: $saved"
Stop-Process -Name notepad

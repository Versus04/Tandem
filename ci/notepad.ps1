# Can a program type and save with the keyboard on this machine? Uses no Tandem code.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/desktop-checks.ps1"
Assert-HostedRunner

Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class DesktopWindow {
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowText(IntPtr hwnd, StringBuilder title, int size);

    public static bool Matches(int processId, string expectedTitle) {
        var hwnd = GetForegroundWindow();
        uint pid;
        GetWindowThreadProcessId(hwnd, out pid);
        if (pid != processId) return false;
        var title = new StringBuilder(512);
        GetWindowText(hwnd, title, title.Capacity);
        return title.ToString().EndsWith(expectedTitle, StringComparison.Ordinal);
    }
}
"@
$shell = New-Object -ComObject WScript.Shell
$path = Join-Path $env:RUNNER_TEMP 'tandem-test.txt'

function Send-Keys([string]$window, [string]$keys) {
    foreach ($try in 1..20) {
        if ($editor.HasExited) { throw 'Notepad exited early.' }
        $null = $shell.AppActivate($editor.Id)
        Start-Sleep -Milliseconds 500
        if (!$editor.HasExited -and [DesktopWindow]::Matches($editor.Id, $window)) {
            [System.Windows.Forms.SendKeys]::SendWait($keys)
            return
        }
    }
    throw "Notepad did not show $window"
}

$editor = Start-Process notepad -PassThru
try {
    Send-Keys 'Notepad' 'buy milk'
    Send-Keys 'Notepad' '^s'
    Send-Keys 'Save As' "$path{ENTER}"

    foreach ($try in 1..20) { if (Test-Path $path) { break }; Start-Sleep -Milliseconds 500 }
    $saved = (Get-Content $path -Raw).Trim()
    if ($saved -ne 'buy milk') { throw "Saved the wrong text: $saved" }
    "Typed and saved: $saved"
} finally {
    if (!$editor.HasExited) { Stop-Process -InputObject $editor }
}

# Can a program type, press keys and press buttons on this machine? Uses no Tandem code.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This clicks and types. It only runs on a GitHub machine.' }

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, UIAutomationClientsideProviders, System.Windows.Forms
# Without these, classic controls show up as a plain "Pane".
$providers = [AppDomain]::CurrentDomain.GetAssemblies() | Where-Object { $_.GetName().Name -eq 'UIAutomationClientsideProviders' }
[System.Windows.Automation.ClientSettings]::RegisterClientSideProviderAssembly($providers.GetName())
$ui = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

function Find-Element($root, [scriptblock]$fits, [string]$what) {
    foreach ($try in 1..20) {
        foreach ($e in $root.FindAll($scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
            if (& $fits $e.Current) { return $e }
        }
        Start-Sleep -Milliseconds 500
    }
    'On screen:' | Out-Host
    foreach ($e in $root.FindAll($scope::Subtree, [System.Windows.Automation.Condition]::TrueCondition)) {
        $c = $e.Current
        "  $($c.ControlType.ProgrammaticName) | $($c.ClassName) | $($c.AutomationId) | $($c.Name)" | Out-Host
    }
    throw "Not found: $what"
}
function Set-Text($element, [string]$text) {
    $element.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($text)
}

$path = Join-Path $env:RUNNER_TEMP 'tandem-test.txt'
Start-Process notepad
$window = $null
foreach ($try in 1..40) {
    $window = $ui::RootElement.FindAll($scope::Children, [System.Windows.Automation.Condition]::TrueCondition) |
        Where-Object { $_.Current.Name -like '*Notepad*' } | Select-Object -First 1
    if ($window) { break }
    Start-Sleep -Milliseconds 500
}
if (-not $window) { throw 'Notepad did not open' }
"Opened: $($window.Current.Name)"

$editor = Find-Element $window { param($c) $c.ControlType.ProgrammaticName -in 'ControlType.Edit', 'ControlType.Document' } 'text editor'
Set-Text $editor 'buy milk'
'Typed without the keyboard'

$editor.SetFocus()
[System.Windows.Forms.SendKeys]::SendWait('^s')
$name = Find-Element $window { param($c) $c.AutomationId -eq '1001' -and $c.ControlType.ProgrammaticName -eq 'ControlType.Edit' } 'file name field'
'Opened Save As with the keyboard'
Set-Text $name $path
$save = Find-Element $window { param($c) $c.AutomationId -eq '1' -and $c.ControlType.ProgrammaticName -eq 'ControlType.Button' } 'Save button'
$save.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()

foreach ($try in 1..20) { if (Test-Path $path) { break }; Start-Sleep -Milliseconds 500 }
$saved = Get-Content $path -Raw
if ($saved.Trim() -ne 'buy milk') { throw "Saved the wrong text: $saved" }
"Saved without the mouse: $($saved.Trim())"

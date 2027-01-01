$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/desktop-checks.ps1"

function Assert-Rejected([scriptblock]$check) {
    try { & $check } catch { return }
    throw "Unexpected success: $check"
}

$actions = $env:GITHUB_ACTIONS
$runner = $env:RUNNER_ENVIRONMENT
try {
    $env:GITHUB_ACTIONS = 'true'
    $env:RUNNER_ENVIRONMENT = 'self-hosted'
    Assert-Rejected { Assert-HostedRunner }
    $env:RUNNER_ENVIRONMENT = $null
    Assert-Rejected { Assert-HostedRunner }
    $env:RUNNER_ENVIRONMENT = 'github-hosted'
    Assert-HostedRunner
    $env:GITHUB_ACTIONS = $null
    Assert-Rejected { Assert-HostedRunner }
} finally {
    $env:GITHUB_ACTIONS = $actions
    $env:RUNNER_ENVIRONMENT = $runner
}

Assert-ProbeResult 0 '{"elements":2,"usable":1}'
Assert-Rejected { Assert-ProbeResult 1 '{"elements":2}' }
foreach ($sample in @('{"elements":1,"usable":1}', '{"elements":0}', '{}', '{"elements":"2"}', 'invalid', '')) {
    Assert-Rejected { Assert-ProbeResult 0 $sample }
}
'Desktop check tests passed.'

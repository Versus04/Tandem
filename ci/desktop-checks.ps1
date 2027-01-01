function Assert-HostedRunner {
    if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
        throw 'Desktop checks require a GitHub-hosted runner.'
    }
}

function Assert-ProbeResult([int]$exitCode, [string]$json) {
    if ($exitCode -ne 0) { throw "ui-probe exited with code $exitCode" }
    $report = ConvertFrom-Json -InputObject $json -ErrorAction Stop
    if (($report.elements -isnot [int] -and $report.elements -isnot [long]) -or $report.elements -lt 2) {
        throw 'Expected at least one control below the Notepad window.'
    }
}

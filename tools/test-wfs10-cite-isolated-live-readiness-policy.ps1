param()

$ErrorActionPreference = 'Stop'
$gate = Join-Path $PSScriptRoot 'test-wfs10-cite-isolated-live-readiness.ps1'
if (-not (Test-Path -LiteralPath $gate -PathType Leaf)) {
    throw 'WFS 1.0 CITE isolated live readiness gate is missing'
}
$output = (& pwsh -NoProfile -File $gate -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'WFS10_CITE_LIVE_TASK_ENV_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_LIVE_ENDPOINT_BINDING_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_LIVE_IDENTITY_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_LIVE_ADMIN_BOUNDARY_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_ISOLATED_LIVE_READINESS_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE isolated live readiness self-test failed'
}
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($gate, [ref]$tokens, [ref]$errors)
if (@($errors).Count -ne 0) { throw 'WFS 1.0 CITE isolated live readiness gate does not parse' }
$dockerCommands = @($ast.FindAll({
            param($node)
            $node -is [Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -ceq 'docker'
        }, $true))
if ($dockerCommands.Count -ne 2) {
    throw 'WFS 1.0 CITE isolated live readiness Docker inspection cardinality differs'
}
$gateText = Get-Content -Raw -LiteralPath $gate -Encoding UTF8
if ($gateText -notmatch 'function Assert-AdminIdentityBoundary' -or
    $gateText -notmatch 'rest/about/version\.json' -or
    $gateText -notmatch 'WFS10_CITE_LIVE_ADMIN_BOUNDARY=PASS') {
    throw 'WFS 1.0 CITE isolated live readiness does not verify the administrator boundary'
}
$allowed = @('compose', 'ps', 'port')
foreach ($command in $dockerCommands) {
    $words = @($command.CommandElements | ForEach-Object {
            if ($_ -is [Management.Automation.Language.StringConstantExpressionAst]) {
                $_.Value.ToLowerInvariant()
            }
        } | Where-Object { $null -ne $_ })
    if ($words -cnotcontains 'compose' -or
        ($words -cnotcontains 'ps' -and $words -cnotcontains 'port')) {
        throw 'WFS 1.0 CITE isolated live readiness uses a non-read-only Docker command'
    }
    foreach ($word in $words) {
        if ($word -in @('up', 'down', 'start', 'stop', 'restart', 'build', 'pull', 'push', 'rm',
                'rmi', 'prune', 'create', 'run', 'exec', 'kill')) {
            throw 'WFS 1.0 CITE isolated live readiness contains a mutating Docker command'
        }
    }
}
Write-Output 'WFS10_CITE_ISOLATED_LIVE_READ_ONLY_POLICY=PASS'
Write-Output 'WFS10_CITE_ISOLATED_LIVE_READINESS_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0

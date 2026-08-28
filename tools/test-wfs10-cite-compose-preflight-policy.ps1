param()

$ErrorActionPreference = 'Stop'
$preflight = Join-Path $PSScriptRoot 'test-wfs10-cite-compose-preflight.ps1'
$fixtureValidator = Join-Path $PSScriptRoot 'test-wfs10-cite-standard-fixture.ps1'
if (-not (Test-Path -LiteralPath $preflight -PathType Leaf)) {
    throw 'WFS 1.0 CITE Compose preflight is missing'
}
if (-not (Test-Path -LiteralPath $fixtureValidator -PathType Leaf)) {
    throw 'WFS 1.0 CITE standard fixture validator is missing'
}
$validatorResult = (& pwsh -NoProfile -File $fixtureValidator -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $validatorResult -notmatch 'WFS10_CITE_STANDARD_FIXTURE_EXACT_TYPES_SELF_TEST=PASS' -or
    $validatorResult -notmatch 'WFS10_CITE_STANDARD_FIXTURE_XML_SELF_TEST=PASS' -or
    $validatorResult -notmatch 'WFS10_CITE_STANDARD_FIXTURE_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE standard fixture validator self-test failed'
}
$result = (& pwsh -NoProfile -File $preflight -SelfTest 2>&1 | Out-String)
$selfTestExit = $LASTEXITCODE
if ($selfTestExit -ne 0 -or
    $result -notmatch 'WFS10_CITE_COMPOSE_SERVICE_SET_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_COMPOSE_PROJECT_ISOLATION_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_COMPOSE_PORT_CONFLICT_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_COMPOSE_LF_SCRIPT_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_COMPOSE_PREFLIGHT_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE Compose preflight self-test failed'
}

$tokens = $null
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile(
    $preflight,
    [ref]$tokens,
    [ref]$parseErrors
)
if (@($parseErrors).Count -ne 0) {
    throw 'WFS 1.0 CITE Compose preflight does not parse'
}
$dockerCommands = @($ast.FindAll({
            param($node)
            $node -is [Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -ceq 'docker'
        }, $true))
if ($dockerCommands.Count -lt 6) {
    throw 'WFS 1.0 CITE Compose preflight omits required read-only Docker inspection'
}
$forbidden = @('build', 'create', 'up', 'start', 'run', 'exec', 'down', 'rm', 'stop', 'kill',
    'restart', 'pull', 'push', 'import', 'load', 'tag', 'rmi', 'prune')
$sawComposeConfig = $false
foreach ($command in $dockerCommands) {
    $literalWords = @($command.CommandElements | ForEach-Object {
            if ($_ -is [Management.Automation.Language.StringConstantExpressionAst]) {
                $_.Value.ToLowerInvariant()
            }
        } | Where-Object { $null -ne $_ })
    if (@($literalWords | Where-Object { $forbidden -ccontains $_ }).Count -gt 0) {
        throw 'WFS 1.0 CITE Compose preflight contains a mutating Docker command'
    }
    if ($literalWords -ccontains 'compose' -and $literalWords -ccontains 'config') {
        $sawComposeConfig = $true
    }
}
if (-not $sawComposeConfig) {
    throw 'WFS 1.0 CITE Compose preflight does not resolve Compose configuration'
}
Write-Output 'WFS10_CITE_COMPOSE_READ_ONLY_POLICY=PASS'
Write-Output 'WFS10_CITE_COMPOSE_PREFLIGHT_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0

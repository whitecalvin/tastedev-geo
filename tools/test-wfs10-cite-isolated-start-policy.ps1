param()

$ErrorActionPreference = 'Stop'

function Assert-NoRawStartOutputDisclosure([string]$Text) {
    if (@([regex]::Matches($Text, '\$startOutput')).Count -ne 4 -or
        $Text -match '(?i)(?:Write-(?:Output|Host|Warning|Error|Verbose|Debug)|Out-File|Set-Content|Add-Content)[^\r\n]*\$startOutput') {
        throw 'WFS 1.0 CITE isolated launcher may disclose raw Compose failure output'
    }
}

$launcher = Join-Path $PSScriptRoot 'start-wfs10-cite-isolated.ps1'
if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
    throw 'WFS 1.0 CITE isolated launcher is missing'
}
$output = (& pwsh -NoProfile -File $launcher -SelfTest 2>&1 | Out-String)
$selfTestExit = $LASTEXITCODE
if ($selfTestExit -ne 0 -or
    $output -notmatch 'WFS10_CITE_START_EXPLICIT_APPLY_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_START_SERVICE_SCOPE_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_START_FAILURE_CLEANUP_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_START_FAILURE_CLASSIFIER_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_START_ATTEMPT_EVIDENCE_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_ISOLATED_START_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE isolated launcher self-test failed'
}
$tokens = $null
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($launcher, [ref]$tokens, [ref]$parseErrors)
if (@($parseErrors).Count -ne 0) { throw 'WFS 1.0 CITE isolated launcher does not parse' }
$dockerCommands = @($ast.FindAll({
            param($node)
            $node -is [Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -ceq 'docker'
        }, $true))
$composeUp = @()
$composeDown = @()
foreach ($command in $dockerCommands) {
    $words = @($command.CommandElements | ForEach-Object {
            if ($_ -is [Management.Automation.Language.StringConstantExpressionAst]) {
                $_.Value.ToLowerInvariant()
            }
        } | Where-Object { $null -ne $_ })
    if ($words -ccontains 'compose' -and $words -ccontains 'up') { $composeUp += , $words }
    if ($words -ccontains 'compose' -and $words -ccontains 'down') { $composeDown += , $words }
    if ($words -ccontains 'build' -or $words -ccontains 'pull' -or $words -ccontains 'push' -or
        $words -ccontains 'prune' -or $words -ccontains 'rm' -or $words -ccontains 'rmi') {
        throw 'WFS 1.0 CITE isolated launcher contains a forbidden image or resource mutation'
    }
    if ($words -ccontains '--volumes' -or $words -ccontains '-v') {
        throw 'WFS 1.0 CITE isolated launcher may remove fixture volumes'
    }
}
if ($composeUp.Count -ne 1 -or $composeDown.Count -ne 1) {
    throw 'WFS 1.0 CITE isolated launcher must have one start and one failure-cleanup command'
}
$launcherText = Get-Content -Raw -LiteralPath $launcher -Encoding UTF8
if ($launcherText -notmatch 'function Get-ComposeStartFailureClass' -or
    $launcherText -notmatch 'WFS10_CITE_START_FAILURE_CLASS=') {
    throw 'WFS 1.0 CITE isolated launcher does not emit a bounded failure class'
}
if ($launcherText -notmatch '\$AttemptNumber' -or
    $launcherText -notmatch 'FileMode\]::CreateNew' -or
    $launcherText -notmatch 'wfs10-cite-apply-attempt\$suffix\.json' -or
    $launcherText -notmatch 'wfs10-cite-apply-result\$suffix\.json' -or
    @([regex]::Matches($launcherText, 'project = \$ProjectName')).Count -lt 2) {
    throw 'WFS 1.0 CITE isolated launcher does not own project-bound attempt evidence'
}
Assert-NoRawStartOutputDisclosure $launcherText
$leakingText = $launcherText.Replace('$null = $startOutput', 'Write-Output $startOutput')
$leakRejected = $false
try { Assert-NoRawStartOutputDisclosure $leakingText } catch { $leakRejected = $true }
if (-not $leakRejected) { throw 'WFS 1.0 CITE isolated launcher policy accepted raw output disclosure' }
Write-Output 'WFS10_CITE_ISOLATED_START_RAW_OUTPUT_REJECTION_SELF_TEST=PASS'
$up = $composeUp[0]
if ($up -cnotcontains '--no-build' -or $up -cnotcontains '--pull' -or $up -cnotcontains 'never' -or
    $up -cnotcontains 'postgres' -or $up -cnotcontains 'geoserver' -or $up -ccontains 'teamengine') {
    throw 'WFS 1.0 CITE isolated launcher start scope is invalid'
}
Write-Output 'WFS10_CITE_ISOLATED_START_STATIC_POLICY=PASS'
Write-Output 'WFS10_CITE_ISOLATED_START_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0

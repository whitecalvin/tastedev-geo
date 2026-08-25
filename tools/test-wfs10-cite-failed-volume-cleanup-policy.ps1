param()

$ErrorActionPreference = 'Stop'
$cleanup = Join-Path $PSScriptRoot 'remove-wfs10-cite-failed-volumes.ps1'
if (-not (Test-Path -LiteralPath $cleanup -PathType Leaf)) {
    throw 'WFS 1.0 CITE failed-volume cleanup tool is missing'
}
$output = (& pwsh -NoProfile -File $cleanup -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'WFS10_CITE_CLEANUP_FAILURE_RECORD_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_CLEANUP_ATTEMPT_INDEX_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_CLEANUP_VOLUME_SET_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_CLEANUP_EXPLICIT_APPLY_SELF_TEST=PASS' -or
    $output -notmatch 'WFS10_CITE_FAILED_VOLUME_CLEANUP_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE failed-volume cleanup self-test failed'
}
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($cleanup, [ref]$tokens, [ref]$errors)
if (@($errors).Count -ne 0) { throw 'WFS 1.0 CITE failed-volume cleanup does not parse' }
$cleanupText = Get-Content -Raw -LiteralPath $cleanup -Encoding UTF8
if ($cleanupText -notmatch '\$AttemptNumber' -or
    $cleanupText -notmatch 'Get-AttemptRecordSuffix' -or
    $cleanupText -notmatch 'wfs10-cite-volume-cleanup-attempt\$suffix') {
    throw 'WFS 1.0 CITE failed-volume cleanup is not bound to an attempt index'
}
$dockerCommands = @($ast.FindAll({
            param($node)
            $node -is [Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -ceq 'docker'
        }, $true))
$removals = 0
foreach ($command in $dockerCommands) {
    $words = @($command.CommandElements | ForEach-Object {
            if ($_ -is [Management.Automation.Language.StringConstantExpressionAst]) {
                $_.Value.ToLowerInvariant()
            }
        } | Where-Object { $null -ne $_ })
    if ($words -ccontains 'prune' -or $words -ccontains '--force' -or $words -ccontains '-f') {
        throw 'WFS 1.0 CITE failed-volume cleanup contains broad or forced deletion'
    }
    $isRemoval = $words -ccontains 'volume' -and $words -ccontains 'rm'
    $isReadOnly = $words -ccontains 'ps' -or
        ($words -ccontains 'network' -and $words -ccontains 'ls') -or
        ($words -ccontains 'compose' -and $words -ccontains 'config') -or
        ($words -ccontains 'volume' -and
            ($words -ccontains 'ls' -or $words -ccontains 'inspect'))
    if ($isRemoval) { $removals++ }
    if (-not $isRemoval -and -not $isReadOnly) {
        throw 'WFS 1.0 CITE failed-volume cleanup uses an unapproved Docker command'
    }
}
if ($removals -ne 1) { throw 'WFS 1.0 CITE failed-volume cleanup removal cardinality differs' }
Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_STATIC_POLICY=PASS'
Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0

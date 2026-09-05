param([string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'))

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$scratch = Join-Path $root ("target\capture-request-policy-{0}" -f $PID)
New-Item -ItemType Directory -Path $scratch -Force | Out-Null

function Assert-Rejected([hashtable]$Request, [string]$Label) {
    $manifest = Join-Path $scratch ("{0}.json" -f $Label)
    @{ schema_version = 1; requests = @($Request) } |
        ConvertTo-Json -Depth 16 |
        Set-Content -LiteralPath $manifest -Encoding utf8
    try {
        & (Join-Path $PSScriptRoot 'capture-reference.ps1') `
            -RequestManifest $manifest `
            -OutputRoot (Join-Path $scratch ("output-{0}" -f $Label)) `
            -EnvFile $EnvFile `
            -MaxAttempts 1
        throw "$Label was not rejected"
    } catch {
        if ($_.Exception.Message -eq "$Label was not rejected") { throw }
    }
}

$base = @{
    id = 'policy'
    feature_id = 'P0-004'
    path = '/wfs'
    query = @{}
    expected_kind = 'success'
    body_kind = 'xml'
}
Assert-Rejected ($base + @{
    method = 'POST'
    request_content_type = 'application/xml'
    request_body = '<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>'
}) 'write-root'
Assert-Rejected ($base + @{
    method = 'POST'
    request_content_type = 'application/xml'
    request_body = '<!DOCTYPE x><wfs:GetPropertyValue xmlns:wfs="http://www.opengis.net/wfs/2.0"/>'
}) 'doctype'
Assert-Rejected ($base + @{
    method = 'POST'
    request_content_type = 'application/json'
    request_body = '{}'
}) 'content-type'
Assert-Rejected ($base + @{
    method = 'GET'
    request_content_type = 'application/xml'
    request_body = '<GetCapabilities/>'
}) 'get-body'

$resolvedScratch = (Resolve-Path -LiteralPath $scratch).Path
$resolvedTarget = (Resolve-Path -LiteralPath (Join-Path $root 'target')).Path
if (-not $resolvedScratch.StartsWith($resolvedTarget + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'unsafe capture policy scratch path'
}
Remove-Item -LiteralPath $resolvedScratch -Recurse -Force
Write-Output 'CAPTURE_REQUEST_POLICY_CASES=4'
Write-Output 'CAPTURE_REQUEST_POLICY_GATE=PASS'

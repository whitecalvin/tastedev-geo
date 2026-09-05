[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$failures = [System.Collections.Generic.List[string]]::new()

function Assert-Path {
    param(
        [Parameter(Mandatory)]
        [string]$RelativePath,
        [ValidateSet('Any', 'Leaf', 'Container')]
        [string]$Kind = 'Any'
    )

    $path = Join-Path $projectRoot $RelativePath
    $exists = switch ($Kind) {
        'Leaf' { Test-Path -LiteralPath $path -PathType Leaf }
        'Container' { Test-Path -LiteralPath $path -PathType Container }
        default { Test-Path -LiteralPath $path }
    }
    if (-not $exists) {
        $failures.Add("missing path: $RelativePath")
    }
}

$requiredFiles = @(
    'AGENTS.md',
    'PROJECT_GOALS.md',
    'MASTER_IMPLEMENTATION_PROMPT.md',
    'CODEX_PROMPTS.md',
    'IMPLEMENTATION_PLAN.md',
    'IMPLEMENTATION_STATUS.md',
    'RELEASE_READINESS.md',
    '.env',
    '.env.example',
    'LICENSE.md',
    'THIRD_PARTY_NOTICES.md',
    'Cargo.toml',
    'Cargo.lock'
)
foreach ($relativePath in $requiredFiles) {
    Assert-Path -RelativePath $relativePath -Kind Leaf
}

$requiredDirectories = @(
    'LICENSES',
    'docs',
    'tools',
    'tests',
    'geoserver',
    '.qualification',
    '.qualification-evidence',
    'docs/project-history/geoserver-rust-root'
)
foreach ($relativePath in $requiredDirectories) {
    Assert-Path -RelativePath $relativePath -Kind Container
}

$requiredVariables = @(
    'GEOSERVER_SOURCE',
    'RUST_PROJECT',
    'TARGET_VERSION',
    'REFERENCE_URL',
    'GEOSERVER_DATA_DIR',
    'POSTGIS_URL'
)
$environment = @{}
$envPath = Join-Path $projectRoot '.env'
if (Test-Path -LiteralPath $envPath -PathType Leaf) {
    foreach ($line in Get-Content -LiteralPath $envPath) {
        if ($line -match '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') {
            $environment[$Matches[1]] = $Matches[2].Trim().Trim('"').Trim("'")
        }
    }
}
foreach ($name in $requiredVariables) {
    if (-not $environment.ContainsKey($name) -or [string]::IsNullOrWhiteSpace($environment[$name])) {
        $failures.Add("missing environment variable: $name")
    }
}

foreach ($name in @('GEOSERVER_SOURCE', 'RUST_PROJECT', 'GEOSERVER_DATA_DIR')) {
    if ($environment.ContainsKey($name) -and
        -not [string]::IsNullOrWhiteSpace($environment[$name]) -and
        -not (Test-Path -LiteralPath $environment[$name])) {
        $failures.Add("inaccessible environment path: $name")
    }
}

if ($environment.ContainsKey('RUST_PROJECT') -and
    -not [string]::IsNullOrWhiteSpace($environment['RUST_PROJECT'])) {
    $configuredRoot = [IO.Path]::GetFullPath($environment['RUST_PROJECT']).TrimEnd('\')
    if ($configuredRoot -ine $projectRoot.TrimEnd('\')) {
        $failures.Add('RUST_PROJECT does not resolve to the integrated repository root')
    }
}

$legacyPatterns = @(
    'Join-Path\s+\$root\s+["'']rust(?:\\|["''])',
    'Join-Path\s+\$projectRoot\s+["'']rust(?:\\|["''])',
    '\.\.\\rust(?:\\|["''])'
)
foreach ($script in Get-ChildItem -LiteralPath (Join-Path $projectRoot 'tools') -Filter '*.ps1' -Recurse -File) {
    $tokens = $null
    $parseErrors = $null
    [Management.Automation.Language.Parser]::ParseFile(
        $script.FullName,
        [ref]$tokens,
        [ref]$parseErrors
    ) | Out-Null
    foreach ($parseError in $parseErrors) {
        $relative = [IO.Path]::GetRelativePath($projectRoot, $script.FullName)
        $failures.Add("PowerShell parse error: $relative line $($parseError.Extent.StartLineNumber)")
    }

    $content = [IO.File]::ReadAllText($script.FullName)
    foreach ($pattern in $legacyPatterns) {
        if ($content -match $pattern) {
            $relative = [IO.Path]::GetRelativePath($projectRoot, $script.FullName)
            $failures.Add("legacy rust child path assumption: $relative")
            break
        }
    }
}

if ($failures.Count -gt 0) {
    Write-Host "project-root integration: FAIL ($($failures.Count))"
    $failures | Sort-Object -Unique | ForEach-Object { Write-Host "- $_" }
    exit 1
}

Write-Host 'project-root integration: PASS'
Write-Host "required files: $($requiredFiles.Count)/$($requiredFiles.Count)"
Write-Host "required directories: $($requiredDirectories.Count)/$($requiredDirectories.Count)"
Write-Host "required environment names: $($requiredVariables.Count)/$($requiredVariables.Count)"
Write-Host 'environment values disclosed: false'

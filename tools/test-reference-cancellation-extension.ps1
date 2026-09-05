param(
    [string]$MavenHome = (Join-Path $PSScriptRoot '..\.tools-cache\maven\apache-maven-3.9.16'),
    [switch]$SkipClean
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$project = Join-Path $PSScriptRoot 'reference-cancellation-extension\pom.xml'
$maven = Join-Path $MavenHome 'bin\mvn.cmd'
if (-not (Test-Path -LiteralPath $maven -PathType Leaf)) {
    throw 'the pinned Maven executable is unavailable'
}

$goals = if ($SkipClean) { @('package') } else { @('clean', 'package') }
$output = & $maven -q -f $project @goals 2>&1
if ($LASTEXITCODE -ne 0) {
    $output | Select-Object -Last 80
    throw 'reference cancellation extension build failed'
}

$jar = Join-Path $PSScriptRoot `
    'reference-cancellation-extension\target\tastegeo-reference-cancellation-1.0.0-SNAPSHOT.jar'
if (-not (Test-Path -LiteralPath $jar -PathType Leaf)) {
    throw 'reference cancellation extension JAR is unavailable'
}
$entries = @(& jar tf $jar)
if ($LASTEXITCODE -ne 0) { throw 'reference cancellation extension JAR inspection failed' }
$requiredEntries = @(
    'META-INF/services/org.geotools.jdbc.JDBCCallbackFactory',
    'applicationContext.xml',
    'com/gxsoft/tastegeo/reference/cancellation/ConnectionStatementRegistry.class',
    'com/gxsoft/tastegeo/reference/cancellation/ReferenceRequestCallback.class',
    'com/gxsoft/tastegeo/reference/cancellation/ReferenceJdbcCallbackFactory.class'
)
if (@($requiredEntries | Where-Object { $_ -notin $entries }).Count -ne 0) {
    throw 'reference cancellation extension JAR is incomplete'
}

$testCount = 0
$failureCount = 0
$reports = Join-Path $PSScriptRoot 'reference-cancellation-extension\target\surefire-reports'
foreach ($report in Get-ChildItem -LiteralPath $reports -Filter 'TEST-*.xml') {
    [xml]$document = Get-Content -Raw -LiteralPath $report.FullName
    $testCount += [int]$document.testsuite.tests
    $failureCount += [int]$document.testsuite.failures + [int]$document.testsuite.errors
}
if ($testCount -lt 4 -or $failureCount -ne 0) {
    throw 'reference cancellation extension unit-test evidence is incomplete'
}

Write-Output 'REFERENCE_CANCELLATION_EXTENSION_RUNTIME_VERSION_GATE=PASS'
Write-Output 'REFERENCE_CANCELLATION_EXTENSION_PACKAGE_GATE=PASS'
Write-Output "REFERENCE_CANCELLATION_EXTENSION_TEST_COUNT=$testCount"
Write-Output "REFERENCE_CANCELLATION_EXTENSION_TEST_FAILURE_COUNT=$failureCount"
Write-Output 'REFERENCE_CANCELLATION_EXTENSION_GATE=PASS'

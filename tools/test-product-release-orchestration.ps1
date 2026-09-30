[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$windows = Get-Content -LiteralPath (Join-Path $root 'release.windows.json') -Raw | ConvertFrom-Json -Depth 30
$prepareArgs = @($windows.commands.prepare[0].arguments)
if ($prepareArgs -notcontains '-PrepareExecutableOnly') { throw 'Windows preparation must build only the unsigned executable.' }
if (@($windows.signing.artifacts).Count -ne 1 -or [string]$windows.signing.artifacts[0] -notlike '*tastegeo-server.exe') {
    throw 'The pre-package signing gate must contain exactly the server executable.'
}
$finalizeText = $windows.commands.finalize | ConvertTo-Json -Depth 20 -Compress
$finalizeIds = @($windows.commands.finalize | ForEach-Object { [string]$_.checkpointId })
if (($finalizeIds -join ',') -cne 'package-installers,sign-msi,sign-nsis,write-metadata') {
    throw "Windows finalize checkpoint order differs: $($finalizeIds -join ', ')"
}
foreach ($stage in $windows.commands.finalize) {
    if ([string]::IsNullOrWhiteSpace([string]$stage.checkpointId) -or @($stage.outputs).Count -eq 0) {
        throw 'Every TasteGeo Windows finalize stage must be independently checkpointed with hashed outputs.'
    }
}
$packageStage = $windows.commands.finalize | Where-Object checkpointId -CEQ 'package-installers' | Select-Object -First 1
if ($null -ne $packageStage.PSObject.Properties['requiredPaths'] -and
    @($packageStage.requiredPaths).Count -ne 0) {
    throw 'The package-installers stage must not require MSI or NSIS outputs before it runs.'
}
foreach ($stageId in @('sign-msi','sign-nsis')) {
    $stage = $windows.commands.finalize | Where-Object checkpointId -CEQ $stageId | Select-Object -First 1
    if (@($stage.recoverableInputs).Count -ne 1 -or @($stage.authenticodeOutputs).Count -ne 1) {
        throw "Windows signing stage lacks failure recovery or Authenticode verification: $stageId"
    }
}
$requiredOrder = @(
    'tools/build-windows-release.ps1',
    '-UsePreparedExecutable',
    'tastegeo_{version}_windows_x64.msi',
    'tastegeo_{version}_windows_x64-setup.exe',
    'tools/write-windows-release-metadata.ps1'
)
$cursor = -1
foreach ($token in $requiredOrder) {
    $next = $finalizeText.IndexOf($token, $cursor + 1, [StringComparison]::Ordinal)
    if ($next -lt 0) { throw "Windows signed-package order is missing: $token" }
    $cursor = $next
}
$windowsBuilder = Get-Content -LiteralPath (Join-Path $root 'tools/build-windows-release.ps1') -Raw
foreach ($token in @(
    'install-windows-native-service.ps1',
    'remove-windows-native-service.ps1',
    'register-service.ps1',
    'unregister-service.ps1',
    'nssm.exe',
    'Compress-Archive',
    "@('wix', 'nsis')"
)) {
    if (-not $windowsBuilder.Contains($token, [StringComparison]::Ordinal)) { throw "Windows package contract is missing: $token" }
}
$linuxBuilder = Get-Content -LiteralPath (Join-Path $root 'tools/prepare-linux-release.ps1') -Raw
foreach ($token in @(
    '$CARGO_TARGET_DIR/release/tastegeo-server',
    'TasteGeo release binary is missing or empty',
    'tastegeo.service',
    'install-daemon.sh',
    'remove-daemon.sh',
    'tar.gz',
    '.deb',
    '.AppImage',
    'ssh-keygen',
    '$linuxBuildRevision = $BinarySourceRevision',
    'Application build inputs changed after the reusable Linux binary source revision.',
    # TASTEDEV 편입(2026-10-01): 설치 이름 tastedev-geo, 옛 이름 tastegeo 는 Provides · Replaces · Conflicts
    "`$linuxPackageName = 'tastedev-geo'",
    '"identifier":"com.gxsoft.tastedev.geo"',
    'Provides: %s\nReplaces: %s\nConflicts: %s\n'
)) {
    if (-not $linuxBuilder.Contains($token, [StringComparison]::OrdinalIgnoreCase)) { throw "Linux package contract is missing: $token" }
}
$package = Get-Content -LiteralPath (Join-Path $root 'package.json') -Raw | ConvertFrom-Json
foreach ($name in @(
    'release:product:check','release:product:draft','release:product:publish',
    'release:product:resume','release:product:force','website:publish','website:publish:check'
)) {
    if ($null -eq $package.scripts.PSObject.Properties[$name]) { throw "Standard npm command is missing: $name" }
}
$adapter = Get-Content -LiteralPath (Join-Path $root 'tools/invoke-product-release.ps1') -Raw
$whitespaceGate = $adapter.LastIndexOf('Assert-ReleaseWhitespace', [StringComparison]::Ordinal)
$tagConfirmation = $adapter.LastIndexOf('Confirm-ReleaseTag -ExpectedTag', [StringComparison]::Ordinal)
$versionMutation = $adapter.LastIndexOf('Set-TasteGeoReleaseVersion `', [StringComparison]::Ordinal)
if ($whitespaceGate -lt 0 -or $tagConfirmation -lt 0 -or $versionMutation -lt 0 -or
    $whitespaceGate -gt $tagConfirmation -or $tagConfirmation -gt $versionMutation) {
    throw 'Release whitespace validation must run before exact-tag confirmation and version mutation.'
}
foreach ($token in @("'diff', '--check'", "'diff', '--cached', '--check'", "ls-files --others --exclude-standard")) {
    if (-not $adapter.Contains($token, [StringComparison]::Ordinal)) {
        throw "Release whitespace validation does not cover all Git input states: $token"
    }
}
foreach ($token in @(
    "'release.windows.json'",
    "'tools/prepare-linux-release.ps1'",
    "'tools/write-linux-native-package.ps1'",
    "'tools/write-windows-native-package.ps1'",
    "@('signing', 'signed', 'prepared')",
    '$configMatchesOrHasSafeFinalizeRepair',
    '$windowsCheckpointToAdvance.configSha256 = $windowsConfigHash',
    '$linuxParameters.BinarySourceRevision = $resumeApplicationSourceCommit'
)) {
    if (-not $adapter.Contains($token, [StringComparison]::Ordinal)) {
        throw "Windows finalize-config repair cannot preserve and advance the signed executable checkpoint: $token"
    }
}
if ($adapter.Contains('promote-website-release.ps1', [StringComparison]::Ordinal)) {
    throw 'The TasteGeo adapter still contains a product-specific website promotion path.'
}
Write-Output 'TasteGeo package and release orchestration contract verified.'

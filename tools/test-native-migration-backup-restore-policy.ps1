$ErrorActionPreference = 'Stop'
$tool = Join-Path $PSScriptRoot 'test-native-migration-backup-restore.ps1'
if (-not (Test-Path -LiteralPath $tool -PathType Leaf)) {
    throw 'native migration rehearsal is missing'
}
$text = Get-Content -LiteralPath $tool -Raw -Encoding UTF8
foreach ($required in @(
        'source_remained_read_only = $true',
        'isolated_target_used = $true',
        "excludedTopLevelDirectories = @('cache', 'logs', 'temp', 'tmp')",
        '[IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete',
        'release_evidence = $false',
        'observed_rpo_seconds = 0',
        'restore_readiness = $true',
        'rollback_readiness = $true',
        '[IO.FileMode]::CreateNew',
        'output must be a new directory below target')) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw "native migration marker is missing: $required"
    }
}
foreach ($forbidden in @('REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION',
        'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN')) {
    if ($text.Contains($forbidden, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'native migration rehearsal consumes a differential credential'
    }
}
Write-Output 'NATIVE_MIGRATION_BACKUP_RESTORE_POLICY=PASS'

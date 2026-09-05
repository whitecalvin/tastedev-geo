param(
    [Parameter(Mandatory)][string]$LibraryDirectory,
    [ValidateSet('Audit', 'Install', 'Rollback')][string]$Mode = 'Audit',
    [switch]$ServerStopped
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$outputRoot = Join-Path $root 'target\reference-imagen-cache-patch'
$cacheJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar'
$patchedJar = Join-Path $outputRoot 'concurrent-tile-cache-0.9.2.jar'
$backupJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar.tastegeo-original'

function Get-FileDigest([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

function Get-ZipEntryDigests([string]$Path) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $result = @{}
        foreach ($entry in $archive.Entries) {
            if ($result.ContainsKey($entry.FullName)) {
                throw 'duplicate JAR entry is not allowed'
            }
            $stream = $entry.Open()
            try {
                $hasher = [Security.Cryptography.SHA256]::Create()
                try {
                    $digest = [Convert]::ToHexString($hasher.ComputeHash($stream))
                } finally {
                    $hasher.Dispose()
                }
            } finally {
                $stream.Dispose()
            }
            $result[$entry.FullName] = $digest
        }
        return $result
    } finally {
        $archive.Dispose()
    }
}

function Test-ArchivePatch([string]$Original, [string]$Patched) {
    $originalEntries = Get-ZipEntryDigests $Original
    $patchedEntries = Get-ZipEntryDigests $Patched
    $className = 'org/eclipse/imagen/media/cache/CachedTileImpl.class'
    $ownerKeyName = 'org/eclipse/imagen/media/cache/CachedTileImpl$OwnerKey.class'
    $tileKeyName = 'org/eclipse/imagen/media/cache/CachedTileImpl$TileKey.class'

    if (-not $originalEntries.ContainsKey($className) -or
        -not $patchedEntries.ContainsKey($className) -or
        -not $patchedEntries.ContainsKey($ownerKeyName) -or
        -not $patchedEntries.ContainsKey($tileKeyName)) {
        throw 'ImageN replacement class set is incomplete'
    }
    $extras = @($patchedEntries.Keys | Where-Object { -not $originalEntries.ContainsKey($_) })
    if ($extras.Count -ne 2 -or $ownerKeyName -notin $extras -or $tileKeyName -notin $extras) {
        throw 'patched JAR contains an unexpected entry change'
    }
    foreach ($entryName in $originalEntries.Keys) {
        if (-not $patchedEntries.ContainsKey($entryName)) {
            throw 'patched JAR removed an original entry'
        }
        if ($entryName -ne $className -and
            $originalEntries[$entryName] -ne $patchedEntries[$entryName]) {
            throw 'patched JAR changed an unrelated entry'
        }
    }
    if ($originalEntries[$className] -eq $patchedEntries[$className]) {
        throw 'patched JAR did not replace the vulnerable class'
    }
    if (@($originalEntries.Keys | Where-Object { $_ -match '^META-INF/.*\.(SF|RSA|DSA|EC)$' }).Count -ne 0) {
        throw 'signed upstream JAR requires a signature-aware patch process'
    }
}

foreach ($path in @($cacheJar)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'deployed ImageN cache dependency is unavailable'
    }
}

if ($Mode -in @('Audit', 'Install')) {
    if (-not (Test-Path -LiteralPath $patchedJar -PathType Leaf)) {
        throw 'verified ImageN cache patch is unavailable'
    }
    $auditOriginal = if (Test-Path -LiteralPath $backupJar -PathType Leaf) {
        $backupJar
    } else {
        $cacheJar
    }
    Test-ArchivePatch -Original $auditOriginal -Patched $patchedJar
    Write-Output 'IMAGEN_CACHE_PATCH_ARCHIVE_GATE=PASS'
}

if ($Mode -eq 'Audit') {
    exit 0
}
if (-not $ServerStopped) {
    throw 'installation and rollback require an explicitly stopped reference server'
}

$temporaryJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar.tastegeo-pending'
if (Test-Path -LiteralPath $temporaryJar) {
    Remove-Item -LiteralPath $temporaryJar -Force
}

if ($Mode -eq 'Install') {
    $patchedDigest = Get-FileDigest $patchedJar
    if ((Get-FileDigest $cacheJar) -eq $patchedDigest) {
        Write-Output 'IMAGEN_CACHE_PATCH_INSTALL=ALREADY_INSTALLED'
        exit 0
    }
    if (-not (Test-Path -LiteralPath $backupJar -PathType Leaf)) {
        Copy-Item -LiteralPath $cacheJar -Destination $backupJar
    } elseif ((Get-FileDigest $cacheJar) -ne (Get-FileDigest $backupJar)) {
        Test-ArchivePatch -Original $backupJar -Patched $cacheJar
        $deployedEntries = Get-ZipEntryDigests $cacheJar
        $rebuiltEntries = Get-ZipEntryDigests $patchedJar
        $replacementNames = @(
            'org/eclipse/imagen/media/cache/CachedTileImpl.class',
            'org/eclipse/imagen/media/cache/CachedTileImpl$OwnerKey.class',
            'org/eclipse/imagen/media/cache/CachedTileImpl$TileKey.class'
        )
        if (@($replacementNames | Where-Object {
                    $deployedEntries[$_] -ne $rebuiltEntries[$_]
                }).Count -ne 0) {
            throw 'deployed JAR is neither the preserved original nor an equivalent verified patch'
        }
    }
    Copy-Item -LiteralPath $patchedJar -Destination $temporaryJar
    if ((Get-FileDigest $temporaryJar) -ne $patchedDigest) {
        throw 'staged ImageN patch digest mismatch'
    }
    [IO.File]::Move($temporaryJar, $cacheJar, $true)
    if ((Get-FileDigest $cacheJar) -ne $patchedDigest) {
        throw 'deployed ImageN patch digest mismatch'
    }
    Write-Output 'IMAGEN_CACHE_PATCH_INSTALL=PASS'
    exit 0
}

if (-not (Test-Path -LiteralPath $backupJar -PathType Leaf)) {
    throw 'preserved ImageN original is unavailable'
}
$backupDigest = Get-FileDigest $backupJar
if ((Get-FileDigest $cacheJar) -eq $backupDigest) {
    Write-Output 'IMAGEN_CACHE_PATCH_ROLLBACK=ALREADY_ROLLED_BACK'
    exit 0
}
Copy-Item -LiteralPath $backupJar -Destination $temporaryJar
if ((Get-FileDigest $temporaryJar) -ne $backupDigest) {
    throw 'staged ImageN rollback digest mismatch'
}
[IO.File]::Move($temporaryJar, $cacheJar, $true)
if ((Get-FileDigest $cacheJar) -ne $backupDigest) {
    throw 'restored ImageN original digest mismatch'
}
Write-Output 'IMAGEN_CACHE_PATCH_ROLLBACK=PASS'

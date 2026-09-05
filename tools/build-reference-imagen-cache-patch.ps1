param(
    [Parameter(Mandatory)][string]$LibraryDirectory
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$sourceRoot = Join-Path $PSScriptRoot 'reference-imagen-cache-patch'
$outputRoot = Join-Path $root 'target\reference-imagen-cache-patch'
$classRoot = Join-Path $outputRoot 'classes'
$testClassRoot = Join-Path $outputRoot 'test-classes'
$deployedCacheJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar'
$preservedCacheJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar.tastegeo-original'
$cacheJar = if (Test-Path -LiteralPath $preservedCacheJar -PathType Leaf) {
    $preservedCacheJar
} else {
    $deployedCacheJar
}
$coreJar = Join-Path $LibraryDirectory 'imagen-core-0.9.2.jar'
$patchedJar = Join-Path $outputRoot 'concurrent-tile-cache-0.9.2.jar'

foreach ($path in @($cacheJar, $coreJar)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'pinned ImageN dependency is unavailable'
    }
}
foreach ($command in @('javac', 'java', 'jar')) {
    if ($null -eq (Get-Command $command -ErrorAction SilentlyContinue)) {
        throw 'required JDK tool is unavailable'
    }
}
if ($null -eq (Get-Command 'javap' -ErrorAction SilentlyContinue)) {
    throw 'required JDK ABI inspection tool is unavailable'
}

if (Test-Path -LiteralPath $outputRoot) {
    $resolved = [IO.Path]::GetFullPath($outputRoot)
    $expectedParent = [IO.Path]::GetFullPath((Join-Path $root 'target')).TrimEnd(
        [IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $resolved.StartsWith($expectedParent, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'patch output is outside the isolated target boundary'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
New-Item -ItemType Directory -Path $classRoot, $testClassRoot | Out-Null
$classpath = "$cacheJar$([IO.Path]::PathSeparator)$coreJar"
$source = Join-Path $sourceRoot 'src\org\eclipse\imagen\media\cache\CachedTileImpl.java'
$testSource = Join-Path $sourceRoot 'test\CacheCollisionRegression.java'

& javac -encoding UTF-8 -cp $classpath -d $classRoot $source
if ($LASTEXITCODE -ne 0) { throw 'ImageN cache patch compilation failed' }
& javac -encoding UTF-8 -cp $classpath -d $testClassRoot $testSource
if ($LASTEXITCODE -ne 0) { throw 'ImageN cache regression compilation failed' }

$runtimeLibraries = Join-Path $LibraryDirectory '*'
$originalLog = Join-Path $outputRoot 'original-regression.log'
$originalRuntimeClasspath = "$cacheJar$([IO.Path]::PathSeparator)$runtimeLibraries"
& java -cp "$testClassRoot$([IO.Path]::PathSeparator)$originalRuntimeClasspath" `
    CacheCollisionRegression *> $originalLog
$originalExitCode = $LASTEXITCODE
if ($originalExitCode -eq 0) {
    throw 'unpatched ImageN cache unexpectedly accepted the collision regression'
}
if (-not (Select-String -LiteralPath $originalLog `
        -SimpleMatch 'distinct owners with colliding hash codes share a tile' -Quiet)) {
    throw 'unpatched ImageN cache failed for an unrelated reason'
}
Write-Output 'IMAGEN_CACHE_ORIGINAL_COLLISION_REPRODUCED=true'

Copy-Item -LiteralPath $cacheJar -Destination $patchedJar
$replacementClasses = @(Get-ChildItem -LiteralPath (
        Join-Path $classRoot 'org\eclipse\imagen\media\cache') -Filter 'CachedTileImpl*.class' -File)
if ($replacementClasses.Count -ne 3) { throw 'ImageN cache replacement class set is incomplete' }
& jar --update --file $patchedJar --date='2026-01-01T00:00:00Z' `
    -C $classRoot 'org/eclipse/imagen/media/cache/CachedTileImpl.class' `
    -C $classRoot 'org/eclipse/imagen/media/cache/CachedTileImpl$OwnerKey.class' `
    -C $classRoot 'org/eclipse/imagen/media/cache/CachedTileImpl$TileKey.class'
if ($LASTEXITCODE -ne 0) { throw 'ImageN cache patch assembly failed' }

$patchedClasspath = "$patchedJar$([IO.Path]::PathSeparator)$runtimeLibraries"
& java -cp "$testClassRoot$([IO.Path]::PathSeparator)$patchedClasspath" CacheCollisionRegression
if ($LASTEXITCODE -ne 0) { throw 'patched ImageN cache failed the collision regression' }

$entries = @(& jar tf $patchedJar | Where-Object { $_ -match '^org/eclipse/imagen/media/cache/CachedTileImpl.*\.class$' })
if ($entries.Count -ne 3) { throw 'patched ImageN cache archive is invalid' }

function Get-CachedTileAbi([string]$Archive) {
    $lines = @(& javap -private -s -classpath $Archive `
            'org.eclipse.imagen.media.cache.CachedTileImpl')
    if ($LASTEXITCODE -ne 0) { throw 'ImageN cache ABI inspection failed' }
    return @($lines | ForEach-Object {
            ($_ -replace '<[^<>]*>', '').Trim()
        } | Where-Object {
            $_ -match '^(public|protected|private|final|descriptor:)'
        })
}

$originalAbi = Get-CachedTileAbi $cacheJar
$patchedAbi = Get-CachedTileAbi $patchedJar
if (@(Compare-Object -ReferenceObject $originalAbi -DifferenceObject $patchedAbi).Count -ne 0) {
    throw 'patched ImageN cache public and package ABI differs from the original'
}
Write-Output 'IMAGEN_CACHE_PATCH_CLASS_COUNT=3'
Write-Output 'IMAGEN_CACHE_PATCH_ABI_GATE=PASS'
Write-Output 'IMAGEN_CACHE_PATCH_BUILD_GATE=PASS'

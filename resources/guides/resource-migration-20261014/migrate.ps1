param([switch] $DeferActive)
$ErrorActionPreference = 'Stop'
$workspaceRoot = 'D:\works\projects\GXSOFT\TASTEDEV'
$productRoot = Join-Path $workspaceRoot 'sources\v1.0\tastedev-geo'
$sourceRoot = Join-Path $workspaceRoot 'resources'
$destinationRoot = Join-Path $productRoot 'resources'
$reportRoot = Join-Path $destinationRoot 'guides\resource-migration-20261014'
$relativeFolders = @(
    'branding\tastedev-geo-soft-type-20261002',
    'guides\tastegeo-test-servers-102',
    'guides\product-user-guides-20261004\geo',
    'guides\product-user-guides-next\geo',
    'verification\tastegeo-admin-login-language-20261005',
    'verification\release-tools\installer-images-20261010\geo',
    'verification\sources\v1.0\tastedev-geo',
    'verification\dev-01\tasks\tastedev-geo'
)
function Get-Manifest([string] $folder) {
    $records = [System.Collections.Generic.List[object]]::new()
    $queue = [System.Collections.Generic.Queue[string]]::new()
    $queue.Enqueue($folder)
    while ($queue.Count -gt 0) {
        foreach ($entry in Get-ChildItem -LiteralPath $queue.Dequeue() -Force) {
            $relative = [IO.Path]::GetRelativePath($folder, $entry.FullName)
            if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                $records.Add([ordered]@{ path=$relative; type='link'; target=@($entry.Target); linkType=$entry.LinkType })
            } elseif ($entry.PSIsContainer) {
                $records.Add([ordered]@{ path=$relative; type='directory' })
                $queue.Enqueue($entry.FullName)
            } else {
                $records.Add([ordered]@{ path=$relative; type='file'; length=$entry.Length; sha256=(Get-FileHash -LiteralPath $entry.FullName -Algorithm SHA256).Hash })
            }
        }
    }
    return @($records | Sort-Object { $_.path })
}
$results = @()
$previousReport = Join-Path $reportRoot 'migration.json'
if (Test-Path -LiteralPath $previousReport) { $results = @(Get-Content -LiteralPath $previousReport -Raw | ConvertFrom-Json) }
if ($DeferActive) { $relativeFolders = @($relativeFolders | Where-Object { $_ -ne 'verification\dev-01\tasks\tastedev-geo' }) }
foreach ($relative in $relativeFolders) {
    $source = [IO.Path]::GetFullPath((Join-Path $sourceRoot $relative))
    $destination = [IO.Path]::GetFullPath((Join-Path $destinationRoot $relative))
    if (-not $source.StartsWith($sourceRoot + '\', [StringComparison]::OrdinalIgnoreCase) -or
        -not $destination.StartsWith($destinationRoot + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Path escaped approved roots' }
    if (-not (Test-Path -LiteralPath $source)) { $results += @{ source=$source; destination=$destination; status='SOURCE_ABSENT' }; continue }
    if (Test-Path -LiteralPath $destination) { $results += @{ source=$source; destination=$destination; status='CONFLICT_NOT_OVERWRITTEN' }; continue }
    if ((Get-Item -LiteralPath $source).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Refuse moving linked root' }
    $before = Get-Manifest $source
    $name = $relative.Replace('\','-')
    $manifestPath = Join-Path $reportRoot ($name + '.manifest.json')
    $before | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifestPath -Encoding utf8NoBOM
    New-Item -ItemType Directory -Path ([IO.Path]::GetDirectoryName($destination)) -Force | Out-Null
    # Same-volume directory rename preserves junction entries. Move-Item may
    # materialize empty containers instead; do not traverse their targets.
    [IO.Directory]::Move($source, $destination)
    $after = Get-Manifest $destination
    if (($before | ConvertTo-Json -Depth 8 -Compress) -cne ($after | ConvertTo-Json -Depth 8 -Compress)) { throw "Post-move hash/link mismatch: $destination" }
    $results += @{ source=$source; destination=$destination; status='MOVED_HASH_LINK_VERIFIED'; entries=$before.Count; manifest=$manifestPath }
    $results | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $reportRoot 'migration.json') -Encoding utf8NoBOM
    Write-Output "Verified move: $relative ($($before.Count) entries)"
}
$results | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $reportRoot 'migration.json') -Encoding utf8NoBOM

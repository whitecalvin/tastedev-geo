[CmdletBinding()]
param(
    [switch]$Plan,
    [switch]$Resume,
    [string]$BinarySourceRevision
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$configPath = Join-Path $root 'release.linux.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json -Depth 20
if ($config.schemaVersion -ne 1 -or $config.product.id -cne 'tastegeo') {
    throw 'release.linux.json contract is invalid.'
}
$versionMatch = [regex]::Match(
    (Get-Content -LiteralPath (Join-Path $root $config.versionSource) -Raw),
    '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'
)
if (-not $versionMatch.Success) { throw 'TasteGeo server version is unavailable.' }
$version = $versionMatch.Groups[1].Value
$packageName = ([string]$config.packageNamePattern).Replace('{version}', $version)
$output = [IO.Path]::GetFullPath((Join-Path $root $config.outputDirectory))
$packagePath = Join-Path $output $packageName
$signaturePath = "$packagePath.sig"
# TASTEDEV 제품으로 편입(2026-10-01): 리눅스 설치 이름은 tastedev-geo, 파일은 tastedev-geo-<판>-linux-x86_64.*
# (공용 출시 도구 1.0.98 과 같은 꼴). 옛 설치 이름 tastegeo 는 deb 의 Provides · Replaces · Conflicts 로 이어 준다.
$linuxPackageName = 'tastedev-geo'
$linuxLegacyPackageName = 'tastegeo'
$linuxFileBase = "$linuxPackageName-$version-linux-x86_64"
$debName = "$linuxFileBase.deb"
$appImageName = "$linuxFileBase.AppImage"
$debPath = Join-Path $output $debName
$appImagePath = Join-Path $output $appImageName
$sbomPath = Join-Path $output 'tastegeo-linux-sbom.cdx.json'
$entryPath = Join-Path $output 'release-entry-linux-x86_64.json'

function Test-SshSignature {
    param([string]$Payload, [string]$Signature, [string]$PublicKey)
    if (-not (Test-Path -LiteralPath $Payload -PathType Leaf) -or
        -not (Test-Path -LiteralPath $Signature -PathType Leaf)) { return $false }
    $allowedSigners = Join-Path ([IO.Path]::GetTempPath()) ('tastegeo-signers-' + [guid]::NewGuid().ToString('N'))
    try {
        "$($config.signing.principal) $((Get-Content -LiteralPath $PublicKey -Raw).Trim())" |
            Set-Content -LiteralPath $allowedSigners -Encoding utf8NoBOM
        $startInfo = [Diagnostics.ProcessStartInfo]::new()
        $startInfo.FileName = 'ssh-keygen.exe'
        foreach ($argument in @('-Y','verify','-f',$allowedSigners,'-I',[string]$config.signing.principal,'-n','file','-s',$Signature)) {
            $startInfo.ArgumentList.Add($argument)
        }
        $startInfo.UseShellExecute = $false
        $startInfo.RedirectStandardInput = $true
        $startInfo.RedirectStandardOutput = $true
        $startInfo.RedirectStandardError = $true
        $process = [Diagnostics.Process]::Start($startInfo)
        $bytes = [IO.File]::ReadAllBytes($Payload)
        try {
            $process.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
            $process.StandardInput.Close()
            $process.WaitForExit()
        }
        finally { [Array]::Clear($bytes, 0, $bytes.Length) }
        return $process.ExitCode -eq 0
    }
    catch { return $false }
    finally { Remove-Item -LiteralPath $allowedSigners -Force -ErrorAction SilentlyContinue }
}

Write-Output "TasteGeo Linux x86_64 release $version"
Write-Output "Build host: $($config.user)@$($config.host)"
Write-Output 'Artifact signature: local SSH Ed25519 detached signature'
Write-Output "Package: $packageName"
Write-Output "DEB: $debName"
Write-Output "AppImage: $appImageName"
if ($Plan) {
    Write-Output 'Plan only: no SSH, build, package, signing, or remote state was changed.'
    exit 0
}

$identity = [IO.Path]::GetFullPath((Join-Path ([Environment]::GetFolderPath('UserProfile')) $config.identityFileFromUserProfile))
$publicKey = [IO.Path]::GetFullPath((Join-Path ([Environment]::GetFolderPath('UserProfile')) $config.signing.publicKeyFromUserProfile))
foreach ($path in @($identity, $publicKey)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "SSH release key is missing: $path" }
}
$head = (& git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $head -notmatch '^[0-9a-f]{40}$') { throw 'Git HEAD is unavailable.' }
if (-not [string]::IsNullOrWhiteSpace((& git -C $root status --porcelain --untracked-files=all | Out-String).Trim())) {
    throw 'TasteGeo Linux release requires a clean working tree.'
}
$linuxBuildRevision = $head
if ($Resume -and -not [string]::IsNullOrWhiteSpace($BinarySourceRevision)) {
    if ($BinarySourceRevision -notmatch '^[0-9a-f]{40}$') {
        throw 'The reusable Linux binary source revision is invalid.'
    }
    & git -C $root cat-file -e "$BinarySourceRevision`^{commit}"
    if ($LASTEXITCODE -ne 0) { throw 'The reusable Linux binary source revision is unavailable.' }
    $applicationPaths = @('Cargo.toml', 'Cargo.lock', 'crates', 'assets', 'packaging')
    $applicationChanges = @(& git -C $root diff --name-only $BinarySourceRevision $head -- @applicationPaths)
    if ($LASTEXITCODE -ne 0 -or $applicationChanges.Count -ne 0) {
        throw 'Application build inputs changed after the reusable Linux binary source revision.'
    }
    $linuxBuildRevision = $BinarySourceRevision
    Write-Output "Reusing unchanged Linux application build inputs from $linuxBuildRevision"
}

if ($Resume -and (Test-Path -LiteralPath $entryPath -PathType Leaf)) {
    $entry = Get-Content -LiteralPath $entryPath -Raw | ConvertFrom-Json -Depth 20
    $downloadsValid = $entry.version -ceq $version
    $expectedDownloads = @(
        $packageName, "$packageName.sig", $debName, "$debName.sig",
        $appImageName, "$appImageName.sig", 'tastegeo-linux-sbom.cdx.json'
    )
    $actualDownloads = @($entry.downloads.file | Sort-Object)
    $downloadsValid = $downloadsValid -and
        (($actualDownloads -join "`n") -ceq (($expectedDownloads | Sort-Object) -join "`n"))
    foreach ($download in @($entry.downloads)) {
        $path = Join-Path $output ([string]$download.file)
        $downloadsValid = $downloadsValid -and (Test-Path -LiteralPath $path -PathType Leaf) -and
            (Get-Item -LiteralPath $path).Length -eq [long]$download.size -and
            (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ceq [string]$download.sha256
    }
    if ($downloadsValid -and (Test-SshSignature -Payload $packagePath -Signature $signaturePath -PublicKey $publicKey)) {
        Write-Output "Reusing verified Linux signed package: $packagePath"
        exit 0
    }
}

[IO.Directory]::CreateDirectory($output) | Out-Null
$stagingParent = Join-Path $root 'artifacts\staging'
[IO.Directory]::CreateDirectory($stagingParent) | Out-Null
$staging = Join-Path $stagingParent ("tastegeo-linux-$PID-" + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($staging) | Out-Null
$sourceArchive = Join-Path $staging 'source.tar'
$sourceHashPath = "$sourceArchive.sha256"
$binary = Join-Path $staging 'tastegeo-server'
$provenance = Join-Path $staging 'binary-provenance.json'
$packageDirectory = Join-Path $staging $linuxFileBase
$remoteDirectory = "$($config.releaseSourceRoot)/v${version}-$($linuxBuildRevision.Substring(0,12))"
$target = "$($config.user)@$($config.host)"
$sshOptions = @(
    '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes',
    '-o', 'PreferredAuthentications=publickey', '-o', 'PasswordAuthentication=no',
    '-o', 'KbdInteractiveAuthentication=no', '-o', 'ConnectTimeout=10', '-i', $identity
)

try {
    & git -C $root archive --format=tar --output=$sourceArchive $head
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo source archive creation failed.' }
    $sourceHash = (Get-FileHash -LiteralPath $sourceArchive -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath $sourceHashPath -Value "$sourceHash  source.tar" -Encoding ascii

    # 릴리스마다 소스와 cargo target 이 통째로 남아 1 GB 넘게 쌓인다. 최근 3 개 버전만(버전마다 최신
    # 폴더 하나씩) 남기고 지운다. 이번 릴리스가 쓸 폴더는 무슨 일이 있어도 남긴다.
    $releaseSourceRoot = $config.releaseSourceRoot.TrimEnd('/')
    $listing = @(& ssh.exe @sshOptions $target "ls -1dt '$releaseSourceRoot'/v* 2>/dev/null || true")
    if ($LASTEXITCODE -ne 0) {
        Write-Output '빌드 서버에 닿지 못해 옛 릴리스 폴더 정리를 건너뜁니다.'
    }
    else {
        $entryPattern = "^$([regex]::Escape("$releaseSourceRoot/"))v(?<version>[0-9]+(\.[0-9]+)*)-[0-9a-f]{7,40}$"
        $entries = @($listing | ForEach-Object { ([string]$_).Trim() } | Where-Object { $_ -match $entryPattern } |
            ForEach-Object { [pscustomobject]@{ Path = $_; Version = [regex]::Match($_, $entryPattern).Groups['version'].Value } })
        $versionKey = { param($text) (@($text -split '\.' | ForEach-Object { '{0:D9}' -f [int]$_ }) + @('000000000') * 4)[0..3] -join '.' }
        $keepVersions = [Collections.Generic.HashSet[string]]::new([string[]]@($version))
        foreach ($candidate in @($entries.Version | Sort-Object -Unique |
                Sort-Object -Property @{ Expression = { & $versionKey $_ } } -Descending | Select-Object -First 3)) {
            [void]$keepVersions.Add($candidate)
        }
        $seenVersions = [Collections.Generic.HashSet[string]]::new()
        $staleReleases = @($entries | Where-Object {
            if ($_.Path -eq $remoteDirectory) { return $false }
            if (-not $keepVersions.Contains($_.Version)) { return $true }
            return -not $seenVersions.Add($_.Version)
        })
        if ($staleReleases.Count -gt 0) {
            foreach ($entry in $staleReleases) { Write-Output "옛 릴리스 폴더 지움: $($entry.Path)" }
            $quotedReleases = @($staleReleases | ForEach-Object { "'$($_.Path)'" }) -join ' '
            & ssh.exe @sshOptions $target "rm -rf -- $quotedReleases"
            if ($LASTEXITCODE -ne 0) { Write-Output '옛 릴리스 폴더를 지우지 못했습니다(릴리스는 계속 진행합니다).' }
        }
    }

    $prepareMode = if ($Resume) { 'resume' } else { 'new' }
    $remoteScript = @'
set -Eeuo pipefail
release_dir='__REMOTE__'
mode='__MODE__'
if [[ "$mode" == "new" && -e "$release_dir" ]]; then
  echo "remote release source already exists; use resume" >&2
  exit 1
fi
mkdir -p "$release_dir"
'@
    $remoteScript = $remoteScript.Replace('__REMOTE__', $remoteDirectory).Replace('__MODE__', $prepareMode)
    $remoteScript = $remoteScript.Replace("`r`n", "`n") + "`n"
    $remoteScriptBase64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($remoteScript))
    & ssh.exe @sshOptions $target "printf '%s' '$remoteScriptBase64' | base64 -d | bash"
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo remote release directory preparation failed.' }

    & scp.exe -q @sshOptions $sourceArchive $sourceHashPath "${target}:$remoteDirectory/"
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo source upload failed.' }
    $buildScript = @'
set -Eeuo pipefail
release_dir='__REMOTE__'
cargo='__CARGO__'
cd "$release_dir"
sha256sum -c source.tar.sha256
if [[ ! -d source ]]; then
  mkdir source
  tar -xf source.tar -C source
fi
cd source
export CARGO_TARGET_DIR="$release_dir/target"
"$cargo" build --locked --release --all-features -p tastegeo-server --bin tastegeo-server
  binary="$CARGO_TARGET_DIR/release/tastegeo-server"
  if [[ ! -s "$binary" ]]; then
    echo "TasteGeo release binary is missing or empty: $binary" >&2
    exit 1
  fi
digest="$(sha256sum "$binary" | awk '{print $1}')"
cp "$binary" "$release_dir/tastegeo-server"
packager='/home/whitecalvin/.cargo/bin/cargo-packager'
if [[ ! -x "$packager" ]]; then
  '/home/whitecalvin/.cargo/bin/cargo' install cargo-packager --locked --version 0.11.8
fi
rm -rf "$release_dir/installers"
mkdir -p "$release_dir/installers"
cat > "$release_dir/packager.linux.json" <<'JSON'
{"name":"tastegeo","productName":"TasteGeo","version":"__VERSION__","identifier":"com.gxsoft.tastedev.geo","publisher":"GXSOFT","description":"TasteGeo native geospatial server","authors":["GXSOFT"],"icons":["__REMOTE__/source/assets/pwa/pwa-icon-512.png"],"binaries":[{"path":"tastegeo-server","main":true}],"binariesDir":"__REMOTE__","outDir":"__REMOTE__/installers","formats":["deb","appimage"],"resources":[{"src":"__REMOTE__/source/packaging/linux/tastegeo.service","target":"packaging/tastegeo.service"},{"src":"__REMOTE__/source/packaging/linux/install-daemon.sh","target":"packaging/install-daemon.sh"},{"src":"__REMOTE__/source/packaging/linux/remove-daemon.sh","target":"packaging/remove-daemon.sh"},{"src":"__REMOTE__/source/docs/native-config.example.json","target":"config/native-config.example.json"}],"linux":{"generateDesktopEntry":true},"deb":{"packageName":"__PACKAGE_NAME__","section":"utils","priority":"optional"}}
JSON
"$packager" --config "$release_dir/packager.linux.json"
deb_count="$(find "$release_dir/installers" -maxdepth 1 -type f -name '*.deb' | wc -l)"
appimage_count="$(find "$release_dir/installers" -maxdepth 1 -type f -name '*.AppImage' | wc -l)"
[[ "$deb_count" == 1 && "$appimage_count" == 1 ]]
cp "$(find "$release_dir/installers" -maxdepth 1 -type f -name '*.deb')" "$release_dir/__DEB__"
cp "$(find "$release_dir/installers" -maxdepth 1 -type f -name '*.AppImage')" "$release_dir/__APPIMAGE__"
# 설치 이름을 확정하고 옛 이름(__LEGACY_NAME__)을 이어 준다(공용 Build-LinuxPackageSet.sh 의 set_deb_package_name 과 같다).
deb_work="$release_dir/deb-rename"
rm -rf "$deb_work"
dpkg-deb --raw-extract "$release_dir/__DEB__" "$deb_work"
control="$deb_work/DEBIAN/control"
sed -i "s/^Package: .*/Package: __PACKAGE_NAME__/" "$control"
sed -i '/^Provides:/d; /^Replaces:/d; /^Conflicts:/d' "$control"
printf 'Provides: %s\nReplaces: %s\nConflicts: %s\n' '__LEGACY_NAME__' '__LEGACY_NAME__' '__LEGACY_NAME__' >>"$control"
grep -Fxq 'Package: __PACKAGE_NAME__' "$control" || { echo 'DEB package name was not set.' >&2; exit 1; }
dpkg-deb --root-owner-group --build "$deb_work" "$release_dir/__DEB__" >/dev/null
rm -rf "$deb_work"
[[ "$(dpkg-deb -f "$release_dir/__DEB__" Package)" == '__PACKAGE_NAME__' ]]
printf '{"schema_version":1,"source_commit":"__HEAD__","candidate_sha256":"%s"}\n' "$digest" > "$release_dir/binary-provenance.json"
'@
    $buildScript = $buildScript.Replace('__REMOTE__', $remoteDirectory).
        Replace('__CARGO__', [string]$config.cargoPath).
        Replace('__HEAD__', $linuxBuildRevision).
        Replace('__VERSION__', $version).
        Replace('__DEB__', $debName).
        Replace('__APPIMAGE__', $appImageName).
        Replace('__PACKAGE_NAME__', $linuxPackageName).
        Replace('__LEGACY_NAME__', $linuxLegacyPackageName).
        Replace("`r`n", "`n") + "`n"
    $buildScriptBase64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($buildScript))
    & ssh.exe @sshOptions $target "printf '%s' '$buildScriptBase64' | base64 -d | bash"
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux release build failed.' }
    & scp.exe -q @sshOptions "${target}:$remoteDirectory/tastegeo-server" $binary
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux binary download failed.' }
    & scp.exe -q @sshOptions "${target}:$remoteDirectory/binary-provenance.json" $provenance
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux provenance download failed.' }
    & scp.exe -q @sshOptions "${target}:$remoteDirectory/$debName" $debPath
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo DEB download failed.' }
    & scp.exe -q @sshOptions "${target}:$remoteDirectory/$appImageName" $appImagePath
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo AppImage download failed.' }

    & (Join-Path $PSScriptRoot 'write-linux-native-package.ps1') `
        -OutputDirectory $packageDirectory -BinaryPath $binary `
        -BinaryProvenancePath $provenance -SourceRevision $head
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux package staging failed.' }
    & tar.exe -czf $packagePath -C $staging (Split-Path -Leaf $packageDirectory)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $packagePath -PathType Leaf)) {
        throw 'TasteGeo Linux tar.gz creation failed.'
    }
    Copy-Item -LiteralPath (Join-Path $packageDirectory 'sbom.cdx.json') -Destination $sbomPath -Force

    if ($Resume -and (Test-Path -LiteralPath $signaturePath -PathType Leaf) -and
        -not (Test-SshSignature -Payload $packagePath -Signature $signaturePath -PublicKey $publicKey)) {
        Remove-Item -LiteralPath $signaturePath -Force
    }
    & (Join-Path $root '..\tools\cross-platform-release\New-SshDetachedSignature.ps1') `
        -InputPath $packagePath -PrivateKeyPath $identity -PublicKeyPath $publicKey `
        -SignaturePath $signaturePath `
        -ExpectedFingerprint ([string]$config.signing.expectedFingerprint) `
        -Principal ([string]$config.signing.principal) -Namespace file
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux artifact signing failed.' }

    foreach ($additionalPackage in @($debPath, $appImagePath)) {
        $additionalSignature = "$additionalPackage.sig"
        if (Test-Path -LiteralPath $additionalSignature -PathType Leaf) {
            Remove-Item -LiteralPath $additionalSignature -Force
        }
        & (Join-Path $root '..\tools\cross-platform-release\New-SshDetachedSignature.ps1') `
            -InputPath $additionalPackage -PrivateKeyPath $identity -PublicKeyPath $publicKey `
            -SignaturePath $additionalSignature `
            -ExpectedFingerprint ([string]$config.signing.expectedFingerprint) `
            -Principal ([string]$config.signing.principal) -Namespace file
        if ($LASTEXITCODE -ne 0) { throw "TasteGeo Linux package signing failed: $additionalPackage" }
    }

    $records = foreach ($path in @(
        $packagePath, $signaturePath, $debPath, "$debPath.sig",
        $appImagePath, "$appImagePath.sig", $sbomPath
    )) {
        $item = Get-Item -LiteralPath $path
        [ordered]@{ file=$item.Name; size=[long]$item.Length; sha256=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() }
    }
    $records | Sort-Object file | ForEach-Object { "$($_.sha256)  $($_.file)" } |
        Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS-linux-x86_64.txt') -Encoding ascii
    [ordered]@{
        schemaVersion=1; product='TasteGeo'; version=$version; tag="v$version"
        platform='linux'; architecture='x64'; serviceName=[string]$config.serviceName
        downloads=@($records)
        signing=[ordered]@{
            type='ssh-ed25519'; namespace='file'; principal=[string]$config.signing.principal
            publicKeyFingerprint=[string]$config.signing.expectedFingerprint
            signaturePublisher=[string]$config.signing.signaturePublisher
        }
    } | ConvertTo-Json -Depth 20 |
        Set-Content -LiteralPath $entryPath -Encoding utf8NoBOM
}
finally {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}
Write-Output "TasteGeo Linux package prepared and signed: $packagePath"

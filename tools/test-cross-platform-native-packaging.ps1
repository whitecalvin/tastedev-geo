param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$linux = Join-Path $root 'packaging\linux\tastegeo.service'
$mac = Join-Path $root 'packaging\macos\com.gxsoft.tastedev.geo.plist'

foreach ($path in @($linux, $mac)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "native package template missing: $([IO.Path]::GetFileName($path))"
    }
}

$linuxText = Get-Content -LiteralPath $linux -Raw -Encoding UTF8
foreach ($token in @(
        'User=tastegeo', 'ExecStart=/opt/tastegeo/bin/tastegeo-server',
        'NoNewPrivileges=true', 'ProtectSystem=strict', 'PrivateTmp=true',
        'ReadOnlyPaths=', 'ReadWritePaths=/srv/tastegeo/data ', 'Restart=on-failure', 'TimeoutStopSec=')) {
    if (-not $linuxText.Contains($token, [StringComparison]::Ordinal)) {
        throw "systemd hardening token missing: $token"
    }
}

[xml]$plist = Get-Content -LiteralPath $mac -Raw -Encoding UTF8
if ($plist.plist.version -cne '1.0') { throw 'launchd plist version is invalid' }
$macText = Get-Content -LiteralPath $mac -Raw -Encoding UTF8
foreach ($token in @(
        '<string>com.gxsoft.tastedev.geo</string>', '/usr/local/tastegeo/bin/tastegeo-server',
        'GEOSERVER_RS_CONFIG_FILE', '/usr/local/etc/tastegeo/native.json',
        '<key>UserName</key>', '<string>_tastegeo</string>', '<key>KeepAlive</key>',
        '<key>ThrottleInterval</key>')) {
    if (-not $macText.Contains($token, [StringComparison]::Ordinal)) {
        throw "launchd policy token missing: $token"
    }
}

Write-Output 'CROSS_PLATFORM_NATIVE_PACKAGING_POLICY=PASS'

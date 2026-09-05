param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$MavenArguments
)

$ErrorActionPreference = 'Stop'
$version = '3.9.16'
$expectedSha512 = 'ed41650d42485cfc243fad22158caf9cbb5dc408ce7a09ddb94dd42a019de929ca43065bfa450612cf12bf78b5cafa3884b96c090de326ff590448c933454af3'
$archiveName = "apache-maven-$version-bin.zip"
$downloadUri = "https://archive.apache.org/dist/maven/maven-3/$version/binaries/$archiveName"
$cacheRoot = Join-Path $PSScriptRoot '..\.tools-cache\maven'
$archivePath = Join-Path $cacheRoot $archiveName
$distribution = Join-Path $cacheRoot "apache-maven-$version"
$maven = Join-Path $distribution 'bin\mvn.cmd'

New-Item -ItemType Directory -Path $cacheRoot -Force | Out-Null
if (-not (Test-Path -LiteralPath $maven)) {
    if (-not (Test-Path -LiteralPath $archivePath)) {
        Invoke-WebRequest -Uri $downloadUri -OutFile $archivePath -TimeoutSec 120
    }
    $actual = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA512).Hash.ToLowerInvariant()
    if ($actual -ne $expectedSha512) {
        Remove-Item -LiteralPath $archivePath -Force
        throw 'Maven archive checksum verification failed'
    }
    $staging = Join-Path $cacheRoot ('.extract-' + [guid]::NewGuid().ToString('N'))
    try {
        Expand-Archive -LiteralPath $archivePath -DestinationPath $staging
        $extracted = Join-Path $staging "apache-maven-$version"
        if (-not (Test-Path -LiteralPath (Join-Path $extracted 'bin\mvn.cmd'))) {
            throw 'Maven archive layout is invalid'
        }
        if (Test-Path -LiteralPath $distribution) {
            Remove-Item -LiteralPath $distribution -Recurse -Force
        }
        Move-Item -LiteralPath $extracted -Destination $distribution
    } finally {
        if (Test-Path -LiteralPath $staging) {
            Remove-Item -LiteralPath $staging -Recurse -Force
        }
    }
}

$sourcePom = Join-Path $PSScriptRoot '..\geoserver\geoserver\src\pom.xml'
& $maven -f $sourcePom @MavenArguments
exit $LASTEXITCODE

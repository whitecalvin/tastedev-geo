$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ci.yml'

if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
    throw 'CI workflow is missing'
}
$content = Get-Content -LiteralPath $workflowPath -Raw
$match = [regex]::Match(
    $content,
    '(?ms)^  network-isolated-build:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)')
if (-not $match.Success) {
    throw 'network-isolated build job is missing'
}
$job = $match.Groups['job'].Value
$supplyMatch = [regex]::Match(
    $content,
    '(?ms)^  supply-chain:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)')
if (-not $supplyMatch.Success) {
    throw 'supply-chain job is missing'
}
$supplyJob = $supplyMatch.Groups['job'].Value
$requiredPatterns = @(
    '(?m)^    permissions:\r?$',
    '(?m)^      contents: read\r?$',
    '(?m)^      id-token: write\r?$',
    '(?m)^      - name: Preserve network-isolated server binary\r?$',
    '(?m)^          path: target/network-isolated-target/release/server\r?$',
    '(?m)^      - name: Install pinned Cosign\r?$',
    '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6\s+# v4\.1\.2\r?$',
    '(?m)^          cosign-release: v3\.0\.6\r?$',
    '(?m)^      - name: Preserve rehearsed runtime image\r?$',
    '(?m)^      - name: Verify rehearsed runtime image archive\r?$',
    '(?m)^        run: \./tools/test-hosted-runtime-artifact\.ps1 -ArchivePath target/oci-context/geoserver-rs-runtime\.tar -EvidenceDirectory target/network-isolated-evidence -ExpectedSourceCommit \$env:GITHUB_SHA\r?$',
    '(?m)^          path: target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^      - name: Create and verify detached runtime signature\r?$',
    '(?m)^        run: \./tools/create-and-verify-sigstore-bundle\.ps1 .*target/network-isolated-target/release/server,target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^      - name: Preserve detached runtime attestations\r?$',
    '(?m)^          name: runtime-detached-attestations\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($job -notmatch $pattern) {
        throw 'network-isolated binary provenance policy drift detected'
    }
}
if (@([regex]::Matches($job,
        '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6\s+# v4\.1\.2\r?$')).Count -ne 1) {
    throw 'network-isolated signing tool cardinality changed'
}
$supplyPatterns = @(
    '(?m)^      - name: Install pinned Cosign\r?$',
    '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6\s+# v4\.1\.2\r?$',
    '(?m)^          cosign-release: v3\.0\.6\r?$',
    '(?m)^      - name: Create and verify detached SBOM signature\r?$',
    '(?m)^        run: \./tools/create-and-verify-sigstore-bundle\.ps1 .*target/sbom-attestations.*\*\.cdx\.json.*\r?$',
    '(?m)^      - name: Preserve detached SBOM attestation\r?$',
    '(?m)^          name: cyclonedx-sbom-attestations\r?$'
)
foreach ($pattern in $supplyPatterns) {
    if ($supplyJob -notmatch $pattern) {
        throw 'supply-chain detached attestation policy drift detected'
    }
}
Write-Output 'BINARY_PROVENANCE_POLICY_GATE=PASS'

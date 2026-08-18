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
    '(?m)^      attestations: write\r?$',
    '(?m)^      artifact-metadata: write\r?$',
    '(?m)^      - name: Preserve network-isolated server binary\r?$',
    '(?m)^          path: target/network-isolated-target/release/server\r?$',
    '(?m)^      - name: Attest network-isolated server binary\r?$',
    "(?m)^      - name: Attest network-isolated server binary\r?\n        if: github\.event_name == 'workflow_dispatch'\r?$",
    "(?m)^        continue-on-error: true\r?$",
    "(?m)^        if: github\.event_name == 'workflow_dispatch'\r?$",
    '(?m)^        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6\s+# v4\.2\.2\r?$',
    '(?m)^          subject-path: target/network-isolated-target/release/server\r?$',
    '(?m)^      - name: Preserve rehearsed runtime image\r?$',
    '(?m)^      - name: Verify rehearsed runtime image archive\r?$',
    '(?m)^        run: \./tools/test-hosted-runtime-artifact\.ps1 -ArchivePath target/oci-context/geoserver-rs-runtime\.tar -EvidenceDirectory target/network-isolated-evidence -ExpectedSourceCommit \$env:GITHUB_SHA\r?$',
    '(?m)^          path: target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^      - name: Attest rehearsed runtime image archive\r?$',
    "(?m)^      - name: Attest rehearsed runtime image archive\r?\n        if: github\.event_name == 'workflow_dispatch'\r?$",
    '(?m)^          subject-path: target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^      - name: Verify detached runtime attestations\r?$',
    '(?m)^        run: \./tools/verify-detached-attestations\.ps1 .*target/network-isolated-target/release/server,target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^      - name: Preserve detached runtime attestations\r?$',
    '(?m)^          name: runtime-detached-attestations\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($job -notmatch $pattern) {
        throw 'network-isolated binary provenance policy drift detected'
    }
}
if (@([regex]::Matches($job,
        '(?m)^        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6\s+# v4\.2\.2\r?$')).Count -ne 2) {
    throw 'network-isolated binary attestation cardinality changed'
}
$supplyPatterns = @(
    '(?m)^      - name: Attest generated SBOM artifacts\r?$',
    "(?m)^      - name: Attest generated SBOM artifacts\r?\n        if: github\.event_name == 'workflow_dispatch'\r?\n        continue-on-error: true\r?$",
    '(?m)^      - name: Verify detached SBOM attestation\r?$',
    '(?m)^        run: \./tools/verify-detached-attestations\.ps1 .*target/sbom-attestations.*\*\.cdx\.json.*\r?$',
    '(?m)^      - name: Preserve detached SBOM attestation\r?$',
    '(?m)^          name: cyclonedx-sbom-attestations\r?$'
)
foreach ($pattern in $supplyPatterns) {
    if ($supplyJob -notmatch $pattern) {
        throw 'supply-chain detached attestation policy drift detected'
    }
}
Write-Output 'BINARY_PROVENANCE_POLICY_GATE=PASS'

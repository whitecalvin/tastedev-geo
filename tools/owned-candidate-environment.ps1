function Reset-OwnedCandidateEnvironment([Diagnostics.ProcessStartInfo]$StartInfo) {
    $candidateKeys = @(
        $StartInfo.Environment.Keys |
            Where-Object {
                $_.StartsWith('GEOSERVER_RS_', [StringComparison]::OrdinalIgnoreCase)
            }
    )
    foreach ($key in $candidateKeys) {
        $StartInfo.Environment.Remove($key) | Out-Null
    }
}

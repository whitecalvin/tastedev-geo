function Get-EnduranceArgumentMatches {
    param(
        [Parameter(Mandatory)][string]$Arguments,
        [Parameter(Mandatory)][string]$Name,
        [switch]$WithValue
    )

    $suffix = if ($WithValue) { '\s+(?<value>\S+)' } else { '(?=\s|$)' }
    return @([regex]::Matches(
        $Arguments,
        '(?i)(?:^|\s)-' + [regex]::Escape($Name) + $suffix))
}

function Test-EnduranceArgumentValue {
    param(
        [Parameter(Mandatory)][string]$Arguments,
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][string]$Expected
    )

    $matches = Get-EnduranceArgumentMatches -Arguments $Arguments -Name $Name -WithValue
    return $matches.Count -eq 1 -and
        [string]::Equals($matches[0].Groups['value'].Value, $Expected, [StringComparison]::Ordinal)
}

function Test-EnduranceSwitchCount {
    param(
        [Parameter(Mandatory)][string]$Arguments,
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][int]$Expected
    )

    return (Get-EnduranceArgumentMatches -Arguments $Arguments -Name $Name).Count -eq $Expected
}

function Get-UpdatedEnduranceTaskArguments {
    param(
        [Parameter(Mandatory)][string]$Arguments,
        [ValidateRange(0, 1048576)][int]$MinimumStartFreeMemoryMiB = 16384,
        [ValidateRange(0, 1048576)][int]$MinimumFreeMemoryMiB = 4096
    )

    $runtimeMatches = Get-EnduranceArgumentMatches -Arguments $Arguments -Name 'MinimumFreeMemoryMiB' -WithValue
    if ($runtimeMatches.Count -ne 1 -or
        $runtimeMatches[0].Groups['value'].Value -ne [string]$MinimumFreeMemoryMiB) {
        throw 'scheduled endurance runtime memory floor is missing or invalid'
    }

    $startMatches = Get-EnduranceArgumentMatches -Arguments $Arguments -Name 'MinimumStartFreeMemoryMiB' -WithValue
    if ($startMatches.Count -gt 1) { throw 'scheduled endurance start memory floor is duplicated' }
    if ($startMatches.Count -eq 1) {
        return $Arguments.Remove($startMatches[0].Groups['value'].Index, $startMatches[0].Groups['value'].Length).
            Insert($startMatches[0].Groups['value'].Index, [string]$MinimumStartFreeMemoryMiB)
    }

    return $Arguments.Insert(
        $runtimeMatches[0].Index,
        " -MinimumStartFreeMemoryMiB $MinimumStartFreeMemoryMiB")
}

function Assert-EnduranceTaskActionContract {
    param(
        [Parameter(Mandatory)][string]$Arguments,
        [ValidateRange(0, 1048576)][int]$MinimumStartFreeMemoryMiB = 16384,
        [ValidateRange(0, 1048576)][int]$MinimumFreeMemoryMiB = 4096
    )

    $contracts = @(
        (Test-EnduranceArgumentValue $Arguments 'DurationSeconds' '86400'),
        (Test-EnduranceArgumentValue $Arguments 'MaximumReferenceErrors' '0'),
        (Test-EnduranceArgumentValue $Arguments 'MaximumCandidateErrors' '0'),
        (Test-EnduranceArgumentValue $Arguments 'MinimumStartFreeMemoryMiB' ([string]$MinimumStartFreeMemoryMiB)),
        (Test-EnduranceArgumentValue $Arguments 'MinimumFreeMemoryMiB' ([string]$MinimumFreeMemoryMiB)),
        (Test-EnduranceSwitchCount $Arguments 'SkipBuild' 1),
        (Test-EnduranceSwitchCount $Arguments 'ResumeFromCheckpoint' 0)
    )
    if ($contracts -contains $false) { throw 'scheduled endurance action contract is invalid' }
}

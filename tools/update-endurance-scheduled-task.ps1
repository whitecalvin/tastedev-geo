[CmdletBinding()]
param(
    [string]$TaskName = 'TasteGeo-Revision4-86400',
    [ValidateRange(0, 1048576)][int]$MinimumStartFreeMemoryMiB = 16384,
    [ValidateRange(0, 1048576)][int]$MinimumFreeMemoryMiB = 4096,
    [switch]$Apply,
    [PSCredential]$Credential
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'endurance-task-contract.ps1')

$task = Get-ScheduledTask -TaskName $TaskName -ErrorAction Stop
$taskInfo = Get-ScheduledTaskInfo -TaskName $TaskName -ErrorAction Stop
if (@($task.Actions).Count -ne 1 -or @($task.Triggers).Count -ne 1) {
    throw 'scheduled endurance task cardinality is invalid'
}
if ([string]$task.State -ne 'Ready') { throw 'scheduled endurance task is not idle' }
if ($task.Settings.MultipleInstances -ne 'IgnoreNew' -or $task.Settings.RestartCount -ne 0) {
    throw 'scheduled endurance concurrency contract is invalid'
}
if ($null -ne $taskInfo.NextRunTime -and $taskInfo.NextRunTime -ne [datetime]::MinValue) {
    throw 'scheduled endurance task still has a future automatic trigger'
}

$action = $task.Actions[0]
$updatedArguments = Get-UpdatedEnduranceTaskArguments -Arguments ([string]$action.Arguments) `
    -MinimumStartFreeMemoryMiB $MinimumStartFreeMemoryMiB `
    -MinimumFreeMemoryMiB $MinimumFreeMemoryMiB
Assert-EnduranceTaskActionContract -Arguments $updatedArguments `
    -MinimumStartFreeMemoryMiB $MinimumStartFreeMemoryMiB `
    -MinimumFreeMemoryMiB $MinimumFreeMemoryMiB

if (-not $Apply) {
    $alreadyCurrent = [string]::Equals(
        [string]$action.Arguments,
        $updatedArguments,
        [StringComparison]::Ordinal)
    if ($alreadyCurrent) {
        Write-Output 'ENDURANCE_SCHEDULED_TASK_AUDIT=PASS'
    } else {
        Write-Output 'ENDURANCE_SCHEDULED_TASK_AUDIT=UPDATE_REQUIRED'
    }
    exit 0
}

if ($null -eq $Credential) {
    $Credential = Get-Credential -UserName ([string]$task.Principal.UserId) `
        -Message 'Confirm the existing scheduled-task account. The credential is not stored by TasteGeo.'
}
if ($null -eq $Credential) { throw 'scheduled endurance task credential confirmation was cancelled' }
if (-not [string]::Equals(
        $Credential.UserName,
        [string]$task.Principal.UserId,
        [StringComparison]::OrdinalIgnoreCase)) {
    throw 'scheduled endurance task credential identity does not match the existing principal'
}

$newActionParameters = @{
    Execute = [string]$action.Execute
    Argument = $updatedArguments
}
if (-not [string]::IsNullOrWhiteSpace([string]$action.WorkingDirectory)) {
    $newActionParameters['WorkingDirectory'] = [string]$action.WorkingDirectory
}
$newAction = New-ScheduledTaskAction @newActionParameters

$plainPassword = $null
try {
    $plainPassword = $Credential.GetNetworkCredential().Password
    Set-ScheduledTask -TaskName $TaskName -TaskPath ([string]$task.TaskPath) `
        -Action $newAction -User ([string]$task.Principal.UserId) `
        -Password $plainPassword | Out-Null
} finally {
    $plainPassword = $null
    $Credential = $null
}

$verified = Get-ScheduledTask -TaskName $TaskName -ErrorAction Stop
$verifiedInfo = Get-ScheduledTaskInfo -TaskName $TaskName -ErrorAction Stop
if ([string]$verified.State -ne 'Ready' -or @($verified.Actions).Count -ne 1) {
    throw 'scheduled endurance task state changed unexpectedly during update'
}
if ($null -ne $verifiedInfo.NextRunTime -and $verifiedInfo.NextRunTime -ne [datetime]::MinValue) {
    throw 'scheduled endurance task gained a future automatic trigger'
}
Assert-EnduranceTaskActionContract -Arguments ([string]$verified.Actions[0].Arguments) `
    -MinimumStartFreeMemoryMiB $MinimumStartFreeMemoryMiB `
    -MinimumFreeMemoryMiB $MinimumFreeMemoryMiB

Write-Output 'ENDURANCE_SCHEDULED_TASK_UPDATE=PASS'

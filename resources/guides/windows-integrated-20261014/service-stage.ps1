param([ValidateSet('Install','Upgrade','Restart','Stop','Configure','ForeignOwnership','Uninstall')][string]$Stage = 'Install')
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$taskRoot = Join-Path $repo 'resources/verification/windows-integrated-20261014'
$payload = Join-Path $taskRoot 'payload'
$data = Join-Path $taskRoot 'service-data'
$names = @('tastegeo-server-qa-20261014', 'tastegeo-admin-qa-20261014')
$result = [ordered]@{stage=$Stage;started=[DateTime]::UtcNow.ToString('o');pass=$false;operationalDataTouched=$false}
$runId = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfff')
$log = Join-Path $taskRoot ($Stage + '-' + $runId + '.log')
function Read-OwnedServices {
    foreach ($name in $names) {
        $record = Get-CimInstance Win32_Service -Filter "Name='$name'"
        if ($record) {
            if (-not $record.PathName.Contains('"' + (Join-Path $payload 'tastegeo-service.exe') + '"')) { throw 'Foreign service path' }
            [pscustomobject]@{name=$record.Name;state=$record.State;pid=$record.ProcessId;account=$record.StartName;path=$record.PathName}
        }
    }
}
function Config-Hashes {
    if (Test-Path (Join-Path $data 'config')) {
        Get-ChildItem (Join-Path $data 'config') -File | ForEach-Object { [pscustomobject]@{name=$_.Name;sha256=(Get-FileHash $_.FullName).Hash} }
    }
}
function Preserved-Hashes {
    foreach ($directory in @('config','data','setup','state')) {
        $path = Join-Path $data $directory
        if (Test-Path $path) {
            Get-ChildItem $path -File -Recurse | Where-Object Name -ne 'audit.jsonl' | Sort-Object FullName | ForEach-Object {
                [pscustomobject]@{path=$_.FullName.Substring($data.Length);sha256=(Get-FileHash $_.FullName).Hash}
            }
        }
    }
}
function Set-IsolatedEnvironment([string]$Path, [string[]]$Entries) {
    $lines = @([IO.File]::ReadAllLines($Path))
    foreach ($entry in $Entries) {
        $key = $entry.Split('=')[0]
        $lines = @($lines | Where-Object { $_ -notmatch ('^\s*' + [regex]::Escape($key) + '\s*=') }) + $entry
    }
    [IO.File]::WriteAllLines($Path, [string[]]$lines, (New-Object Text.UTF8Encoding($false)))
}
try {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    if (-not ([Security.Principal.WindowsPrincipal]::new($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Administrator token required' }
    $result.before = @(Read-OwnedServices)
    if ($Stage -eq 'Install' -and $result.before.Count) { throw 'Initial service names already exist' }
    if ($Stage -in @('Upgrade','Restart','Configure') -and $result.before.Count -ne 2) { throw 'Both isolated services required' }
    $result.configBefore = @(Config-Hashes)
    if ($Stage -eq 'Uninstall') { $result.preservedBefore = @(Preserved-Hashes) }
    if ($Stage -eq 'Configure') {
        $serverEnv = Join-Path $data 'config/server.env'
        $adminEnv = Join-Path $data 'config/admin.env'
        Set-IsolatedEnvironment $serverEnv @('POSTGIS_URL=postgresql://geo_qa@127.0.0.1:5559/geo_windows_qa?sslmode=disable','GEOSERVER_RS_LOCK_SCHEMA=edit_locks','GEOSERVER_RS_LOCK_PREFIX=qa')
        Set-IsolatedEnvironment $adminEnv @('NEXT_PUBLIC_SITE_URL=http://localhost:3259','TASTEGEO_ADMIN_SESSION_TTL_SECONDS=300','TASTEGEO_OIDC_ISSUER=http://127.0.0.1:8559/realms/tastegeo-isolated','TASTEGEO_OIDC_CLIENT_ID=tastegeo-admin','TASTEGEO_OIDC_REDIRECT_URL=http://localhost:3259/api/auth/oidc/callback','TASTEGEO_OIDC_ROLE_CLAIM=realm_access.roles','TASTEGEO_OIDC_ADMIN_VALUES=gis-admin','TASTEGEO_OIDC_EDITOR_VALUES=gis-editor','TASTEGEO_OIDC_VIEWER_VALUES=gis-viewer','TASTEGEO_OIDC_DEFAULT_ROLE=none')
    }
    if ($Stage -in @('Restart','Configure','Stop')) {
        foreach ($name in @($names[1],$names[0])) { Stop-Service $name; (Get-Service $name).WaitForStatus('Stopped', [TimeSpan]::FromSeconds(30)) }
        if ($Stage -ne 'Stop') { foreach ($name in $names) { Start-Service $name; (Get-Service $name).WaitForStatus('Running', [TimeSpan]::FromSeconds(30)) } }
    } elseif ($Stage -eq 'ForeignOwnership') {
        $foreignData = Join-Path $taskRoot 'foreign-data-must-not-be-created'
        $savedPreference = $ErrorActionPreference
        $ErrorActionPreference = 'Continue' # Windows PowerShell reports expected native stderr as an error record.
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $payload 'register-packaged-services.ps1') -Action Uninstall -InstallRoot $payload -DataRoot $foreignData -IsolationId qa-20261014 -AdminPort 3259 -ServerListen '127.0.0.1:6859' *> $log
        $foreignExit = $LASTEXITCODE
        $ErrorActionPreference = $savedPreference
        if ($foreignExit -eq 0 -or -not (Get-Content $log -Raw).Contains('ownership does not match')) { throw 'Foreign ownership was not rejected' }
        if (Test-Path $foreignData) { throw 'Foreign path was mutated before refusal' }
        $result.expectedRefusal = $true
    } else {
        $action = if ($Stage -eq 'Uninstall') { 'Uninstall' } else { 'Install' }
        # Invoke in a child because the installer's uninstall branch exits its shell.
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $payload 'register-packaged-services.ps1') -Action $action -InstallRoot $payload -DataRoot $data -IsolationId qa-20261014 -AdminPort 3259 -ServerListen '127.0.0.1:6859' *> $log
        if ($LASTEXITCODE) { throw "Installer failed with exit $LASTEXITCODE; see stage log" }
    }
    $result.after = @(Read-OwnedServices)
    $result.configAfter = @(Config-Hashes)
    if ($Stage -eq 'Uninstall') {
        if ($result.after.Count) { throw 'Services still registered after removal' }
        if (-not (Test-Path $data)) { throw 'Preserved data root missing' }
        $result.preservedAfter = @(Preserved-Hashes)
        if (($result.preservedBefore | ConvertTo-Json -Compress) -cne ($result.preservedAfter | ConvertTo-Json -Compress)) { throw 'Settings or fixture files changed during removal' }
    } elseif ($Stage -eq 'Stop') {
        if (@($result.after | Where-Object state -ne 'Stopped').Count) { throw 'Owned service failed to stop' }
    } else {
        $deadline = [DateTime]::UtcNow.AddSeconds(60)
        do {
            $ready = $false
            try {
                $server = Invoke-WebRequest 'http://127.0.0.1:6859/health/ready' -UseBasicParsing -TimeoutSec 2
                $admin = Invoke-WebRequest 'http://127.0.0.1:3259/login' -UseBasicParsing -TimeoutSec 2
                $ready = $server.StatusCode -eq 200 -and $admin.StatusCode -eq 200
            } catch { }
            if (-not $ready) { Start-Sleep -Milliseconds 500 }
        } while (-not $ready -and [DateTime]::UtcNow -lt $deadline)
        if (-not $ready) { throw 'Installed Server/Admin readiness failed' }
        $result.ready = $true
    }
    if ($Stage -eq 'ForeignOwnership' -and ($result.before | ConvertTo-Json -Compress) -cne ($result.after | ConvertTo-Json -Compress)) { throw 'Services changed during foreign refusal' }
    if ($Stage -in @('Upgrade','Restart','ForeignOwnership','Uninstall')) {
        if (($result.configBefore | ConvertTo-Json -Compress) -cne ($result.configAfter | ConvertTo-Json -Compress)) { throw 'Existing config changed unexpectedly' }
    }
    $result.pass = $true
} catch { $result.error = $_.Exception.Message }
finally {
    $result.ended = [DateTime]::UtcNow.ToString('o')
    $result | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $taskRoot ($Stage + '-' + $runId + '.json')) -Encoding UTF8
    $result | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $taskRoot ($Stage + '.json')) -Encoding UTF8
}
if (-not $result.pass) { exit 1 }

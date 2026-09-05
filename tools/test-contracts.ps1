param(
    [string]$Manifest = (Join-Path $PSScriptRoot '..\tests\contracts\core-contracts.json'),
    [string]$Inventory = (Join-Path $PSScriptRoot '..\docs\compatibility\feature-inventory.csv')
)

$ErrorActionPreference = 'Stop'
$contract = Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32
$inventoryRows = Import-Csv -LiteralPath $Inventory
$errors = [Collections.Generic.List[string]]::new()

if ($contract.schema_version -ne 1) { $errors.Add('Unsupported schema_version') }
if ($contract.target_version -ne '${TARGET_VERSION}') { $errors.Add('Target version must remain an environment placeholder') }
if (-not $contract.operations -or $contract.operations.Count -eq 0) { $errors.Add('No operations defined') }

$ids = @{}
foreach ($operation in $contract.operations) {
    foreach ($field in 'feature_id','service','operation','versions','methods','required_parameters','success_formats','error_formats','java_evidence','tests') {
        if ($null -eq $operation.$field -or $operation.$field.Count -eq 0) {
            $errors.Add("$($operation.feature_id): missing $field")
        }
    }
    if ($ids.ContainsKey($operation.feature_id)) { $errors.Add("Duplicate feature_id: $($operation.feature_id)") }
    $ids[$operation.feature_id] = $true
    if (-not ($inventoryRows.feature_id -contains $operation.feature_id)) { $errors.Add("Not in inventory: $($operation.feature_id)") }
    $inventoryFeature = $inventoryRows | Where-Object feature_id -eq $operation.feature_id | Select-Object -First 1
    if ($inventoryFeature.priority -eq 'P0' -and @($operation.fixtures | Where-Object { $_ }).Count -eq 0) {
        $errors.Add("$($operation.feature_id): P0 contract requires fixture evidence")
    }
    foreach ($method in $operation.methods) {
        if ($method -notin 'GET','POST','PUT','DELETE','PATCH') { $errors.Add("$($operation.feature_id): invalid method") }
    }
    foreach ($evidence in $operation.java_evidence) {
        $candidate = Join-Path $PSScriptRoot "..\geoserver\geoserver\$evidence"
        if (-not (Test-Path -LiteralPath $candidate)) { $errors.Add("$($operation.feature_id): missing evidence path") }
    }
    foreach ($fixture in @($operation.fixtures | Where-Object { -not [string]::IsNullOrWhiteSpace([string]$_) })) {
        $fixturePath = Join-Path $PSScriptRoot "..\tests\fixtures\reference\$fixture\metadata.json"
        if (-not (Test-Path -LiteralPath $fixturePath)) { $errors.Add("$($operation.feature_id): missing fixture evidence") }
    }
}

if ($errors.Count -gt 0) {
    $errors | ForEach-Object { Write-Error $_ }
    exit 1
}
Write-Output "CONTRACT_COUNT=$($contract.operations.Count)"
Write-Output 'CONTRACT_VALID=True'

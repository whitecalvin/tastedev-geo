param([string]$EnvFile,[string]$CandidateBinaryPath,[switch]$RequireReleaseEvidence,[switch]$SelfTest)
$arguments = @('-NoProfile','-File',(Join-Path $PSScriptRoot 'test-differential-case.ps1'),'-CaseId','DIFF-004')
if ($EnvFile) { $arguments += @('-EnvFile',$EnvFile) }
if ($CandidateBinaryPath) { $arguments += @('-CandidateBinaryPath',$CandidateBinaryPath) }
if ($RequireReleaseEvidence) { $arguments += '-RequireReleaseEvidence' }
if ($SelfTest) { $arguments += '-SelfTest' }
& pwsh @arguments
exit $LASTEXITCODE

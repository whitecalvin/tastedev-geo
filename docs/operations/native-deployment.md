# Native deployment profile

This runbook covers a container-free TasteGeo installation. It defines the intended contract before
platform-specific evidence is collected; it does not claim that an unobserved platform passed.

## Shared directory contract

Use absolute paths and keep the process independent of its current working directory.

| Purpose | Access |
| --- | --- |
| executable and packaged resources | read-only |
| configuration and imported `data_dir` | read-only |
| cache | read-write, bounded and recoverable |
| durable state | read-write, backed up |
| logs | read-write with rotation |
| temporary files | read-write, bounded and separately removable |

Secrets remain outside configuration snapshots and evidence. Logs, health responses, fixtures, and
service-manager output must not materialize credentials or connection strings.

## Windows x86_64

Run the release binary directly for diagnostic work and through a Windows Service for qualification.
The service uses a dedicated non-administrator account, explicit absolute configuration/data/cache/
state/log/temp paths, automatic restart with a bounded retry policy, and a graceful shutdown timeout.

Qualification must observe all of the following on Windows rather than infer them from a manifest:

- the process token is non-administrator;
- executable, resources, configuration, and data are read-only to the service identity;
- cache, state, log, and temporary roots are writable only where intended;
- startup, readiness, liveness, normal traffic, stop, graceful shutdown, restart, and removal work;
- a forced process failure triggers the configured service recovery without corrupting durable state;
- source commit, `Cargo.lock`, release binary digest, dependency inventory, and SBOM share one
  acceptance binding.

Authenticode is optional until a publisher certificate is provisioned. Artifact and evidence
signature verification remains required independently of Authenticode.

An elevated operator can execute one isolated NSSM lifecycle rehearsal after preparing a loopback
configuration whose data/config paths are readable and cache/state roots writable by LocalService:

```powershell
pwsh -NoProfile -File tools/qualify-windows-native-service.ps1 `
  -ServiceName TasteGeoQualification -BinaryPath <candidate.exe> `
  -ConfigPath <native.json> -OutputDirectory <repository>\target\<new-output> -Apply
```

It installs only a previously absent service, observes readiness, kills the owned child once,
requires NSSM to replace it and restore readiness, stops the service, then removes it only when the
registered application still matches the expected binary. The rehearsal remains non-release
evidence because service stop alone does not prove an application exit code and it does not impersonate
LocalService to prove explicit write denial on configuration/data paths.

Create a detached package only from the exact current Git commit:

```powershell
pwsh -NoProfile -File tools/write-windows-native-package.ps1 `
  -OutputDirectory <new-empty-parent>\tastegeo-windows-x86_64
```

The writer exports the selected commit to an isolated directory, performs a locked all-feature
release build, and binds the executable, any imported LLVM `libunwind.dll`, runtime dependency
metadata, `Cargo.lock`, license notices, dependency inventory, CycloneDX SBOM, configuration
example, runbook, and service tools in `native-package-manifest.json`. The local
manifest intentionally remains release-ineligible until an independent signature and the actual
Windows Service qualification are attached to the same immutable package digest.

Recheck every manifest entry, the PE marker, the SBOM, dependency cardinality, and source binding
without starting the binary:

```powershell
pwsh -NoProfile -File tools/verify-windows-native-package.ps1 `
  -PackageDirectory <package> -ExpectedSourceRevision <full-or-prefix-commit>
```

## Linux x86_64 preview

The Linux package provides a systemd unit using a dedicated user, an explicit working directory,
read-only application/configuration/data paths, and read-write cache/state/log paths. Apply
`NoNewPrivileges`, a private temporary directory, and systemd filesystem protection appropriate to
the installed paths. Promotion from preview requires a clean build and these checks on an actual
Linux host; Windows cross-compilation or an OCI rehearsal is not a substitute.

Create a Linux package from an already verified ELF and its immutable provenance without rebuilding
unchanged source:

```powershell
pwsh -NoProfile -File tools/write-linux-native-package.ps1 `
  -OutputDirectory <new-parent>\tastegeo-linux-x86_64 `
  -BinaryPath <verified-linux-server> `
  -BinaryProvenancePath <verified-preview-binding.json>
```

The writer rejects a digest mismatch and any Cargo/application input change between the binary's
recorded source revision and current HEAD.

## Unsigned Windows/Linux assembly

After both platform package verifiers pass, assemble the manual unsigned transfer set:

```powershell
pwsh -NoProfile -File tools/write-unsigned-native-release-assembly.ps1 `
  -WindowsPackageDirectory <windows-package> `
  -LinuxPackageDirectory <linux-package> `
  -OutputDirectory <new-parent>\tastegeo-unsigned-native-release
```

Verify every SHA-256 record and extract both platform archives into an independent, previously
absent directory:

```powershell
pwsh -NoProfile -File tools/verify-unsigned-native-release-assembly.ps1 `
  -AssemblyDirectory <assembly> `
  -ExtractionDirectory <new-parent>\independent-extraction `
  -ExpectedSourceRevision <commit>
```

This assembly intentionally remains unsigned and release-ineligible. It does not replace final
signature, production rollout, distributed-runtime or independent FFI evidence.

## macOS

The DMG is one signed and notarized Apple Silicon app with the server, the admin console and Node.js.
Opened without `GEOSERVER_RS_CONFIG_FILE` or `GEOSERVER_DATA_DIR`, `tastegeo-server` hands over to the
bundled `admin/scripts/start-macos.mjs`, which:

- creates missing settings, secrets, folders and sample data in `~/Library/Application Support/TASTEGEO`
  and never replaces existing ones;
- runs the server (`native.json`, `server.env`) and the admin console (`web.env`) together and stops
  both when either one ends or the Terminal window closes.

Change the ports in `native.json` and `web.env`. The app does not register a daemon. For an unattended
server, `packaging/macos/com.gxsoft.tastedev.geo.plist` is a launchd template with its own paths and
account; it has not been qualified on a real Mac server. Intel Macs have no package.

## Native rollout and recovery

Use a native reverse proxy or load balancer to mirror safe reads for shadow comparison, move a
bounded fraction to a canary service instance, and automatically restore the previously bound binary
when health or compatibility policy fails. Record the trigger, previous and candidate binary digests,
traffic cardinality, readiness, recovery duration, and state digests. A manual binary replacement is
useful rehearsal evidence but does not satisfy the automatic rollback check.

Migration runs against an isolated target. A backup is incomplete until a restore to a separate
target succeeds and schema, cardinality, and state integrity are verified. Record RTO and RPO without
recording endpoints or credentials.

Run the bounded local native rehearsal with the source-bound package binary. It copies only into an
isolated temporary root, verifies the original tree before and after, restores to two different roots,
and requires readiness and a safe WMS read from both the restore and rollback trees:

```powershell
pwsh -NoProfile -File tools/test-native-migration-backup-restore.ps1 `
  -CandidateBinary <package>\bin\tastegeo-server.exe `
  -EnvFile <private-env-file> -OutputDirectory <repository>\target\<new-output>
```

The migration snapshot excludes the top-level `logs`, `cache`, `temp`, and `tmp` runtime roots;
those are separately writable, bounded, and recreated rather than migrated. Shared reads permit an
active reference process but the before/after source snapshot must remain identical. The summary
contains only counts, durations, hashes, and booleans and remains
`release_evidence=false`. A release PASS still requires approved storage, retention, RTO/RPO policy,
and an operator-observed recovery environment.

## Terminal endurance gate

Before the terminal endurance gate, differential compatibility must be materialized with the exact
packaged executable as the sole `candidate_binary_digest`. Use the native-binary mode documented in
`docs/operations/release-evidence.md`; do not substitute a retained OCI image identity. The dedicated
manual native signer remains subject to separate dispatch approval and independent verification.

After every preceding native gate passes, freeze source, release binary, configuration, fixture, and
acceptance-binding digests. Recheck that no revision 4 process or scheduled instance is active. Only
then, under explicit authorization, start one new zero-state 86,400-second revision 4 run. Preserve a
failure checkpoint and never splice or automatically retry it.

After revision 4, copy `docs/native-final-acceptance-input.template.json` outside the source tree and
replace every placeholder with independently verified exact-candidate evidence. Evaluate it with:

```text
cargo run -p tastegeo-compat-tests --bin native-final-acceptance-gate -- \
  --input <native-final-input.json> --output <new-pass-report.json>
```

Exit 0 is PASS, 2 is FAIL, and 3 is HOLD. This native schema never treats an OCI image digest as the
Windows binary identity and writes an output only for PASS.

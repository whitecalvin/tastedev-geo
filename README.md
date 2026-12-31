# TASTEGEO

TASTEGEO is a spatial data server written in Rust. It publishes maps and features through WMS, WFS,
WMTS, WCS, WPS, CSW and OGC API Features, offers a GeoServer-compatible REST API, and reads an existing
GeoServer data directory. It needs no Java. A browser admin console is included.

Data comes from PostGIS, GeoPackage, Shapefile and GeoTIFF/COG. Uploaded GeoParquet files are converted to
GeoPackage.

- [Install](#install)
- [Build from source](#build-from-source)
- [Run a source build](#run-a-source-build)
- [License](#license)

TASTEGEO is an independent GXSOFT product, not an official GeoServer distribution. Compatibility is
partial and is tracked in [docs/compatibility](docs/compatibility/product-roadmap.md).

## Install

Download the package for your system from
[Releases](https://github.com/whitecalvin/tastedev-geo/releases/latest). Packages are published for
x86_64 Windows and Linux. Node.js, which the admin console needs, is bundled.

`SHA256SUMS.txt` in each release lists the checksum of every file. Compare it before installing:

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt
```

```powershell
Get-FileHash .\tastedev-geo_<version>_windows_x64-setup.exe -Algorithm SHA256
```

### Windows

Requires Windows 10/11 or Windows Server 2019 or later, x64.

- **Installer:** run `tastedev-geo_<version>_windows_x64-setup.exe` or the `.msi`.
- **ZIP:** extract it to a permanent folder, open PowerShell as administrator in that folder and run:

  ```powershell
  .\register-packaged-services.ps1 -Action Install
  ```

Both register the services `tastegeo-server` and `tastegeo-admin` and start them. Read the first admin
password from an administrator PowerShell:

```powershell
Get-Content "$env:ProgramData\tastegeo\setup\initial-admin-password"
```

### Linux

Choose one package. DEB, RPM and tar.gz register the systemd services `tastegeo-server` and
`tastegeo-admin`.

```bash
# Debian, Ubuntu
sudo apt install ./tastedev-geo-<version>-linux-x86_64.deb

# Fedora, RHEL and compatible
sudo dnf install ./tastedev-geo-<version>-linux-x86_64.rpm

# Other distributions with systemd
tar xzf tastedev-geo-<version>-linux-x86_64.tar.gz
cd tastedev-geo-<version>-linux-x86_64
sudo ./install-tastegeo.sh
```

The AppImage is a portable copy and does not register services.

Read the first admin password:

```bash
sudo cat /var/lib/tastegeo/setup/initial-admin-password
```

### macOS

Apple Silicon, macOS 14 or later, from the first release that lists a `.dmg` (0.3.11 and earlier have
none). Open `tastedev-geo-<version>-macos-arm64.dmg`, drag **TASTEGEO** to Applications and open it.
A Terminal window runs the server and the admin console, prints the command that shows the first
password, and opens the console in the browser. Control-C or closing the window stops both.

Settings, secrets and data are created on the first start in `~/Library/Application Support/TASTEGEO`
(`native.json`, `server.env`, `web.env`, `data/`) and kept by upgrades. No background service is
registered.

### After installing

1. Open <http://127.0.0.1:6740> and sign in as `admin` with the first password.
2. Change the password in **System > Admin account**.
3. The OGC endpoint is <http://127.0.0.1:8081/ows>. A first installation includes sample layers.

| | Windows (`%ProgramData%\tastegeo`) | Linux |
| --- | --- | --- |
| Server settings | `config\native.json` | `/etc/tastegeo/native.json` |
| Server tokens | `config\server.env` | `/etc/tastegeo/server.env` |
| Console settings | `config\admin.env` | `/etc/tastegeo/admin.env` |
| Data directory | `data` | `/srv/tastegeo/data` |

To publish an existing GeoServer data directory, set `data_dir` in `native.json` and restart
`tastegeo-server`. Work on a copy: uploaded files are written to that directory.

Both services listen on `127.0.0.1` only. Put a reverse proxy with TLS in front of them to serve other
computers. Upgrading and uninstalling keep the settings and data. The full notes are in
[README-WINDOWS.txt](packaging/windows/README-WINDOWS.txt) and
[README-LINUX.txt](packaging/linux/README-LINUX.txt); for several servers see
[cluster.md](docs/operations/cluster.md) (Korean).

## Build from source

### Requirements

- Git
- [rustup](https://rustup.rs/). It installs the Rust version pinned in
  [rust-toolchain.toml](rust-toolchain.toml).
- A C/C++ compiler: Visual Studio Build Tools with **Desktop development with C++** on Windows, or
  GCC (`sudo apt install build-essential`) on Linux
- Node.js 24.22.2 or later in the 24 series, only for the admin console

PostgreSQL is not needed to build. On Windows, clone into a short path such as `C:\src`; the C
libraries can fail to compile when paths get too long.

### Server

```bash
git clone https://github.com/whitecalvin/tastedev-geo.git
cd tastedev-geo
cargo build --release --locked -p tastegeo-server
```

The result is `target/release/tastegeo-server` (`tastegeo-server.exe` on Windows).

### Admin console

```bash
cd apps/admin
npm ci
npm run build
```

The result is `apps/admin/.next/standalone`.

These commands build the programs, not the installers. The installers are made with GXSOFT's shared
release tools, which are not in this repository.

## Run a source build

1. Copy the sample data to a folder outside the repository and create a folder for the server state:

   ```bash
   mkdir -p "$HOME/tastegeo/state"
   cp -R packaging/sample-data "$HOME/tastegeo/data"
   ```

2. Create two different tokens. Run this once for each:

   ```bash
   node -e "console.log(require('node:crypto').randomBytes(32).toString('base64url'))"
   ```

3. Start the server from the repository root:

   ```bash
   export GEOSERVER_DATA_DIR="$HOME/tastegeo/data"
   export GEOSERVER_RS_STATE_PATH="$HOME/tastegeo/state/runtime-state.json"
   export GEOSERVER_RS_BEARER_TOKEN="<read token>"
   export GEOSERVER_RS_ADMIN_BEARER_TOKEN="<admin token>"
   ./target/release/tastegeo-server
   ```

   In PowerShell, set the same names with `$env:NAME = "value"` and use absolute Windows paths.
   The server listens on `127.0.0.1:8081`; change it with `GEOSERVER_RS_LISTEN_ADDRESS`. In another
   terminal, `tastegeo-server --health-check` succeeds once the server is ready.

4. Copy `apps/admin/.env.example` to `apps/admin/.env.local` and set these values:

   ```text
   TASTEGEO_BASE_URL=http://127.0.0.1:8081
   TASTEGEO_AUTH_MODE=bearer
   TASTEGEO_BEARER_TOKEN=<admin token>
   TASTEGEO_ADMIN_SESSION_SECRET=<random value of at least 32 characters>
   TASTEGEO_ADMIN_PASSWORD_HASH=<value from the next command>
   ```

   `npm run password:hash -- --env` in `apps/admin` asks for a password of at least 12 characters and
   prints the complete `TASTEGEO_ADMIN_PASSWORD_HASH` line.

5. Start the console in `apps/admin` with `npm run dev` and open <http://localhost:3000>.

Settings can also be kept in a JSON file like
[native-config.example.json](docs/native-config.example.json); name its absolute path in
`GEOSERVER_RS_CONFIG_FILE`. Environment variables take precedence over the file.

## Verification

Run the normal quality gates with:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
```

In `apps/admin`, `npm run verify` runs the lint, type check, tests and build of the console.

GitHub Actions is disabled. The repository contains no workflow YAML, so pushes and pull requests
do not start billable automation. Quality, fuzz, supply-chain, packaging and evidence gates run on
operator-controlled local or independently hosted machines. Local supply-chain commands are:

```text
cargo deny check
cargo audit --deny warnings
cargo cyclonedx --format json --all-features
```

Signing remains a separate final-stage operation. Any future signing runner must bind the exact
source and artifact digests and its result must be independently verified. The repository does not
use GitHub Actions OIDC. `tools/test-github-actions-disabled.ps1` fails if workflow YAML is added.

Workspace crates are private and non-publishable. Dependency license policy is enforced for all registry dependencies.

## Access control

The executable is default-deny. An operator may explicitly enable read-only public WMS/WFS/WMTS/WCS with `GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true`; this mode cannot be combined with bearer settings and never enables write or administration operations.

Local Basic authentication accepts only an operator-provisioned Argon2id PHC hash, never a
plaintext startup password. Configure all three of `GEOSERVER_RS_BASIC_USER`,
`GEOSERVER_RS_BASIC_PASSWORD_HASH`, and `GEOSERVER_RS_BASIC_ROLES` (`reader`, `administrator`, or
both), or none of them. This profile is mutually exclusive with anonymous and bearer profiles and
must be deployed behind authenticated TLS. See the security runbook for limits and rotation scope.

## Durable REST state

REST persistence is opt-in through `GEOSERVER_RS_STATE_PATH`. The value must name an absolute file whose existing parent directory is outside the read-only GeoServer data directory. The process never reports the configured path or document contents in errors.

On startup, a present state document is size-bounded and fully validated before its catalog is used to rediscover stores and construct the complete OWS handler graph. Each replacement preserves the previous validated primary as a sibling last-known-good backup. A damaged or missing primary is repaired only after that backup validates and its complete handler graph builds successfully; otherwise startup fails closed. Missing primary and backup falls back to the read-only data-directory import. `GEOSERVER_RS_WATCH_DATA_DIR=true` cannot be combined with durable state because the two inputs have different ownership semantics.

WFS feature-version history is independently made restart-durable with
`GEOSERVER_RS_FEATURE_HISTORY_PATH`. It must be an absolute file in an existing directory outside
the source data directory. Writes use a bounded same-directory temporary file, file synchronization,
atomic replacement, and directory synchronization where supported. Invalid or oversized history
fails startup or the committing request closed without logging the configured path or content.

WFS 2.0.2 corrigendum behavior is an opt-in qualification profile enabled with
`GEOSERVER_RS_WFS_202=true`. The normal runtime remains WFS 2.0.0. When enabled, an unversioned
GetCapabilities request negotiates 2.0.2 while explicit 2.0.0 and client-ordered AcceptVersions
selection remain supported. See [ADR 0527](docs/adr/0527-wfs202-corrigendum-execution-profile.md)
and the [machine-readable execution profile](docs/wfs202-execution-profile.json).

## Operations

- [Native deployment profile](docs/operations/native-deployment.md)
- The Windows package writer produces a source-bound executable, dependency inventory, and
  CycloneDX SBOM without promoting an unsigned or unqualified candidate.
- [Authentication and security boundary](docs/operations/security.md)
- [Durable state backup and recovery](docs/operations/durable-state.md)
- [Shadow, canary, and rollback](docs/operations/shadow-canary-rollback.md)
- [Performance, endurance, and fault evidence](docs/operations/release-evidence.md)
- [Container runtime contract](docs/operations/container-runtime.md)

## License

Copyright (c) 2026 GXSOFT Co., Ltd.

TASTEGEO is free software under the GNU General Public License, version 3 or, at your option, any later
version (`GPL-3.0-or-later`). Versions up to 0.3.10 were offered under `GPL-2.0-or-later`.

- **Use:** free of charge for any purpose, including commercial use. There is no license key,
  activation, time limit or locked feature.
- **Change and share:** you may modify and redistribute it. If you distribute TASTEGEO or a modified
  version, you must do so under the same GPL terms, keep the copyright and license notices, state your changes and
  make the corresponding source code available to the recipients. Changes you only use yourself do
  not have to be published.
- **Your data:** maps, data and styles you publish with TASTEGEO do not become subject to the GPL.
- **No warranty:** the software is provided without warranty, as stated in the license.
- **Paid services:** operation and technical support are offered separately by quotation; see
  [pricing](https://tastedev.net/pricing). They are not needed to use the software.
- **Third-party parts:** dependencies, fonts and sample data keep their own licenses. See
  [NOTICE.md](NOTICE.md) and
  [the sample data sources](packaging/sample-data/SOURCES.rst). [deny.toml](deny.toml) lists the
  licenses accepted for Rust dependencies.
- **Names:** GeoServer is named only to describe compatibility. TASTEGEO is not endorsed by the
  GeoServer project.

This is a summary. The complete terms in [LICENSE.md](LICENSE.md) apply.

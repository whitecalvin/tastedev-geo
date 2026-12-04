TASTEGEO for Linux (x86_64)
===========================

TASTEGEO is an OGC spatial server (WMS, WFS, WMTS, WCS and the GeoServer-compatible REST API)
with a browser admin console.

DEB (Ubuntu / Debian)
---------------------
  sudo apt install ./tastedev-geo-<version>-linux-x86_64.deb

The package bundles Node.js 24.22.3 for the admin console (/usr/lib/tastegeo/node) and starts two
systemd services:

  tastegeo-server.service  tastegeo-server        http://127.0.0.1:8081/ows
  tastegeo-admin.service   admin web console      http://127.0.0.1:6740

Open http://127.0.0.1:6740 and sign in as "admin". The first password is:

  sudo cat /var/lib/tastegeo/setup/initial-admin-password

Change it after the first sign-in: System > Admin account (시스템 › 관리자 계정).
The changed password hash is kept in /var/lib/tastegeo/admin/credentials;
delete that file to fall back to the first password.

tar.gz
------
Bundles Node.js 24.22.3 (node/bin/node); no system Node installation is required.
The installer uses /usr/lib/tastegeo/node and leaves system Node unchanged. Extract, then:

  sudo ./install-tastegeo.sh
  sudo ./uninstall-tastegeo.sh     (keeps settings and data)

AppImage
--------
A portable copy of the server binary, admin web files and Node.js 24.22.3 runtime. It does not register services;
use the DEB or tar.gz for a service installation.

Settings and data
-----------------
  /etc/tastegeo/native.json    server settings (data_dir, listen_address, ...)
  /etc/tastegeo/server.env     server bearer tokens
  /etc/tastegeo/admin.env      admin web settings (port, admin password hash, server token)
  /srv/tastegeo/data           GeoServer data directory; uploaded files and request limits are stored here too
  /var/lib/tastegeo            runtime state, /var/cache/tastegeo tile cache

The service may write only to its own folders. For a data_dir elsewhere, give the user tastegeo write
access to it and add the folder with "systemctl edit tastegeo-server":
  [Service]
  ReadWritePaths=/mnt/gis/data

These files are created only when missing; upgrades keep them. Logs: journalctl -u tastegeo-server -u tastegeo-admin

Sample data: like GeoServer, a first installation copies the sample workspaces topp, sf, tiger, nurc
and ne (/usr/share/tastegeo/sample-data, or sample-data/ in the tar.gz) into an empty /srv/tastegeo/data.
Existing servers (a non-empty data directory or /var/lib/tastegeo/runtime-state.json) are left alone.
Delete the workspaces in the admin console when you no longer need them. Sources: SOURCES.rst there.
On a server already in use, add them any time from Admin > System > Operations > GeoServer sample data
(registered from the read-only sample folder; existing workspaces are left alone).

Cluster (configuration sync): to run several servers behind one load balancer, give every server the
same data directory and a state_path on a shared disk in native.json (for example
"/mnt/shared/tastegeo/runtime-state.json"), and add to /etc/tastegeo/server.env:
  TASTEGEO_CLUSTER_SYNC_SECONDS=5     how often each server checks the shared state file
  TASTEGEO_NODE_NAME=geo-a            optional, unique; the host name and port by default
  TASTEGEO_TRUSTED_PROXIES=10.0.0.5   address of the load balancer, so limits apply per caller
A change made on one server reaches the others within that interval; of two simultaneous changes the
later one is refused (HTTP 409) and can be tried again. Run the same TASTEGEO version on every
server; the admin card shows each server and warns about mixed versions and silent ones. Give every
server its own tile_cache_dir; edits and cleared tiles reach the other caches too. GeoPackage and
Shapefile stores are read-only in a cluster; edit layers in PostGIS. A stopping server answers
/health/ready with 503 for 5 seconds (TASTEGEO_SHUTDOWN_DELAY_SECONDS) before it closes.
Several servers on one host, nginx and restarts without downtime: cluster.md
(/usr/share/doc/tastegeo/cluster.md, or beside this file in the tar.gz; in Korean).
The service may only write to its own folders; add the shared one with "systemctl edit tastegeo-server":
  [Service]
  ReadWritePaths=/mnt/shared/tastegeo
Both services listen on 127.0.0.1 only. Put a reverse proxy (nginx, Caddy) in front to publish them.

Operators, roles and audit
--------------------------
The admin.env administrator can add more operators in the console (Admin > Operators) with the
roles viewer, editor or admin. Accounts are kept in /var/lib/tastegeo/admin/users.json and every
login and change is appended to /var/lib/tastegeo/admin/audit.jsonl (Admin > Audit log).
The dashboard can start, stop and restart tastegeo-server.service (polkit rule
/etc/polkit-1/rules.d/50-tastegeo-admin.rules, admin role only).

Single sign-on (OpenID Connect)
-------------------------------
Add to /etc/tastegeo/admin.env and restart tastegeo-admin:
  TASTEGEO_OIDC_ISSUER=https://idp.example/realms/company
  TASTEGEO_OIDC_CLIENT_ID=tastegeo-admin
  TASTEGEO_OIDC_CLIENT_SECRET=...            (omit for a public client)
  TASTEGEO_OIDC_ROLE_CLAIM=groups            (or realm_access.roles)
  TASTEGEO_OIDC_ADMIN_VALUES=gis-admins
  TASTEGEO_OIDC_EDITOR_VALUES=gis-editors
  TASTEGEO_OIDC_VIEWER_VALUES=staff
Register <site>/api/auth/oidc/callback as the redirect URI (NEXT_PUBLIC_SITE_URL, or set
TASTEGEO_OIDC_REDIRECT_URL). Accounts without a matching value are refused unless
TASTEGEO_OIDC_DEFAULT_ROLE is set.

Migration report
----------------
Copy a GeoServer data directory under /var/lib/tastegeo/migration/<name> and open
Connections > Migration check to see what imports, what needs changes and what is skipped.

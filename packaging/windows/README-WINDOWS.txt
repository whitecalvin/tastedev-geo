TASTEGEO for Windows
====================

TASTEGEO is an OGC spatial server (WMS, WFS, WMTS, WCS and the GeoServer-compatible REST API)
with a browser admin console.

Requirements
------------
- Windows 10/11 or Windows Server 2019 or later, x64
- Node.js 24.22.3 is bundled for the admin web console; no separate Node installation is required.

MSI / setup.exe
---------------
The installer registers two native Windows services hosted by the signed tastegeo-service.exe:

  tastegeo-server             tastegeo-server.exe   http://127.0.0.1:8081/ows
  tastegeo-admin              node admin\server.js  http://127.0.0.1:6740

Both start automatically. Open http://127.0.0.1:6740 and sign in as "admin".
The first password is in an administrators-only file:

  Get-Content "$env:ProgramData\tastegeo\setup\initial-admin-password"

Change it after the first sign-in: System > Admin account (시스템 › 관리자 계정).
The changed password hash is kept in %ProgramData%\tastegeo\state\admin-credentials;
delete that file to fall back to the first password.

ZIP
---
Extract the archive to a permanent folder (for example C:\Program Files\tastedev\geo),
then run in an elevated PowerShell inside that folder:

  .\register-packaged-services.ps1 -Action Install

To remove the services:

  .\register-packaged-services.ps1 -Action Uninstall

Settings and data
-----------------
%ProgramData%\tastegeo\
  config\native.json   server settings (data_dir, listen_address, ...)
  config\server.env    server environment (bearer tokens)
  config\admin.env     admin web environment (port, admin password hash, server token)
  data\  cache\  state\  logs\

The installer creates these files only when they do not exist yet; upgrades and reinstalls keep them.
Uninstalling removes the services and program files but keeps %ProgramData%\tastegeo.
To publish your own GeoServer data directory, set data_dir in config\native.json and restart
the tastegeo-server service.

Sample data: like GeoServer, a first installation copies the sample workspaces topp, sf, tiger,
nurc and ne (sample-data\ in the program folder) into an empty data\ folder. Existing servers
(a non-empty data\ folder or state\runtime-state.json) are left alone. Delete the workspaces in
the admin console when you no longer need them. Sources: sample-data\SOURCES.rst.
On a server already in use, add them any time from Admin > System > Operations > GeoServer sample data
(registered from the read-only sample-data folder; existing workspaces are left alone).

Cluster (configuration sync): to run several servers behind one load balancer, give every server the
same data_dir and a state_path on a shared disk in config\native.json (for example
"\\\\fileserver\\tastegeo\\runtime-state.json"), and add to config\server.env:
  TASTEGEO_CLUSTER_SYNC_SECONDS=5     how often each server checks the shared state file
  TASTEGEO_NODE_NAME=geo-a            optional, unique; the host name and port by default
  TASTEGEO_TRUSTED_PROXIES=10.0.0.5   address of the load balancer, so limits apply per caller
A change made on one server reaches the others within that interval; of two simultaneous changes the
later one is refused (HTTP 409) and can be tried again. Run the same TASTEGEO version on every
server; the admin card shows each server and warns about mixed versions and silent ones. Give every
server its own tile_cache_dir; edits and cleared tiles reach the other caches too. GeoPackage and
Shapefile stores are read-only in a cluster; edit layers in PostGIS. A stopping server answers
/health/ready with 503 for 5 seconds (TASTEGEO_SHUTDOWN_DELAY_SECONDS) before it closes.
Several servers on one host, nginx and restarts without downtime: cluster.md (in Korean)
The services run as NT AUTHORITY\LocalService, which network shares refuse. For a state_path on a share
run the server service as a domain account that may write to the share and to %ProgramData%\tastegeo.

Operators, roles, audit and SSO
-------------------------------
The admin.env administrator can add operators (viewer, editor, admin) in Admin > Operators.
Accounts live in state\users.json and logins and changes in state\audit.jsonl (Admin > Audit log).
The dashboard can start, stop and restart the server service (admin role only).
For single sign-on add TASTEGEO_OIDC_ISSUER, TASTEGEO_OIDC_CLIENT_ID (and _CLIENT_SECRET,
_ROLE_CLAIM, _ADMIN_VALUES, _EDITOR_VALUES, _VIEWER_VALUES) to config\admin.env, register
<site>/api/auth/oidc/callback at the identity provider and restart the admin service.
For the migration report copy a GeoServer data directory under data\migration\<name>.

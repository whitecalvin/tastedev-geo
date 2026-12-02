"""Exercise the current Server binary against an owned loopback PostGIS fixture."""

from pathlib import Path
import hashlib
import json
import os
import shutil
import socket
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid


OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
WORK = ROOT / "target/wms-filter-postgis-20261123"
PG = ROOT / "resources/verification/windows-integrated-20261014/vendor/pgsql/bin"
SERVER = ROOT / "target/release-gate/release/tastegeo-server.exe"
assert WORK.resolve().is_relative_to((ROOT / "target").resolve())
assert not WORK.exists(), "owned test directory already exists"
assert SERVER.is_file()
WORK.mkdir(parents=True)
DATA = WORK / "postgres"
APP_DATA = WORK / "server-data"
APP_DATA.mkdir()


def free_port():
    with socket.socket() as address:
        address.bind(("127.0.0.1", 0))
        return address.getsockname()[1]


pg_port, http_port = free_port(), free_port()
pg_env = {key: value for key, value in os.environ.items() if not key.startswith(("PG", "POSTGIS", "TASTEGEO", "GEOSERVER"))}
pg_env.update(TEMP=str(WORK), TMP=str(WORK), TMPDIR=str(WORK))
flags = subprocess.CREATE_NO_WINDOW


def pg_command(args, data=None, user="audit_owner", expect=0):
    command = [str(PG / args[0]), *map(str, args[1:])]
    if args[0] == "pg_ctl.exe":
        with (WORK / "pg-control.log").open("ab") as output:
            result = subprocess.run(command, input=data, cwd=WORK, env=pg_env, stdout=output, stderr=subprocess.STDOUT, timeout=90, creationflags=flags)
    else:
        result = subprocess.run(command, input=data, cwd=WORK, env=pg_env, capture_output=True, timeout=90, creationflags=flags)
    if (result.returncode == 0) != (expect == 0):
        detail = result.stderr.decode(errors="replace")[:500] if result.stderr else ""
        raise RuntimeError(f"{args[0]} unexpected exit {result.returncode}: {detail}")
    return result


def psql(sql, user="audit_owner", expect=0):
    return pg_command(["psql.exe", "-X", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1", "-p", pg_port, "-U", user, "-d", "postgres"], sql.encode(), user, expect)


def request(path, token=None, body=None, content_type="application/json"):
    headers = {"content-type": content_type}
    if token:
        headers["authorization"] = "Bearer " + token
    payload = json.dumps(body).encode() if isinstance(body, dict) else body
    method = "POST" if payload is not None else "GET"
    call = urllib.request.Request(base + path, data=payload, headers=headers, method=method)
    try:
        with urllib.request.urlopen(call, timeout=25) as response:
            return response.status, response.headers.get("content-type", ""), response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("content-type", ""), error.read()


def kvp(service, operation, **parameters):
    return "/" + service.lower() + "?" + urllib.parse.urlencode({"SERVICE": service, "REQUEST": operation, **parameters})


pg_started = False
server = None
success = False
cases = []
try:
    pg_command(["initdb.exe", "-D", DATA, "-U", "audit_owner", "-A", "trust", "--encoding=UTF8", "--locale=C"])
    pg_command(["pg_ctl.exe", "-D", DATA, "-o", f"-p {pg_port} -h 127.0.0.1", "-l", WORK / "postgres.log", "-w", "start"])
    pg_started = True
    psql("""
        CREATE EXTENSION postgis;
        CREATE ROLE audit_read LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;
        CREATE TABLE audit_rows(id integer PRIMARY KEY, name text, geom geometry(Point,4326));
        INSERT INTO audit_rows VALUES(1,'one',ST_SetSRID(ST_MakePoint(1,1),4326)),(2,'two',ST_SetSRID(ST_MakePoint(2,2),4326));
        CREATE TABLE audit_hidden(id integer PRIMARY KEY, secret text);
        INSERT INTO audit_hidden VALUES(99,'fixture-only');
        REVOKE ALL ON audit_hidden FROM PUBLIC;
        GRANT USAGE ON SCHEMA public TO audit_read;
        GRANT SELECT ON audit_rows TO audit_read;
    """)
    assert psql("SELECT count(*) FROM audit_rows", user="audit_read").stdout.strip() == b"2"
    assert psql("SELECT * FROM audit_hidden", user="audit_read", expect=1).returncode != 0
    assert psql("INSERT INTO audit_rows VALUES(3,'bad',NULL)", user="audit_read", expect=1).returncode != 0
    cases.append({"case": "database-minimum-grants", "read": True, "otherTableDenied": True, "writeDenied": True})

    admin, reader = uuid.uuid4().hex, uuid.uuid4().hex
    base = f"http://127.0.0.1:{http_port}"
    environment = dict(pg_env)
    environment.update(
        GEOSERVER_DATA_DIR=str(APP_DATA),
        GEOSERVER_RS_STATE_PATH=str(WORK / "runtime.json"),
        GEOSERVER_RS_LISTEN_ADDRESS=f"127.0.0.1:{http_port}",
        GEOSERVER_RS_ADMIN_BEARER_TOKEN=admin,
        GEOSERVER_RS_BEARER_TOKEN=reader,
        GEOSERVER_RS_WATCH_DATA_DIR="false",
        GEOSERVER_RS_ONLINE_RESOURCE=base + "/ows",
        POSTGIS_URL=f"postgresql://audit_read@127.0.0.1:{pg_port}/postgres?sslmode=disable",
    )
    with (WORK / "server.log").open("wb") as output:
        server = subprocess.Popen([str(SERVER)], cwd=ROOT, env=environment, stdout=output, stderr=subprocess.STDOUT, creationflags=flags)
    for _ in range(120):
        assert server.poll() is None, "owned server exited"
        try:
            if request("/health/ready")[0] == 200:
                break
        except OSError:
            pass
        time.sleep(0.5)
    else:
        raise RuntimeError("owned server readiness timeout")

    setup = [
        ("/rest/workspaces.json", {"workspace": {"name": "audit"}}),
        ("/rest/workspaces/audit/datastores.json", {"dataStore": {"name": "pg", "workspace": "audit", "type": "PostGIS", "connectionParameters": {"secretReference": {"string": "POSTGIS_URL"}, "schema": {"string": "public"}}}}),
        ("/rest/workspaces/audit/datastores/pg/featuretypes.json", {"featureType": {"name": "safe_view", "srs": "EPSG:4326", "metadata": {"entry": {"@key": "JDBC_VIRTUAL_TABLE", "virtualTable": {"name": "safe_view_native", "sql": "select id, name, geom from audit_rows where id >= %low%", "escapeSql": False, "keyColumn": "id", "geometry": {"name": "geom", "type": "Point", "srid": "4326"}, "parameter": {"name": "low", "defaultValue": "1"}}}}}}),
    ]
    for path, payload in setup:
        status, _, response = request(path, admin, payload)
        assert status in (200, 201), (path, status, response[:500])
        cases.append({"case": "setup:" + path.split("/")[-1], "status": status})
    style = b'<StyledLayerDescriptor><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name="fill">#ff0000</CssParameter></Fill></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>'
    status, _, response = request("/rest/workspaces/audit/styles?name=point", admin, style, "application/vnd.ogc.sld+xml")
    assert status == 201, ("style", status, response[:500])
    cases.append({"case": "setup:style", "status": status})

    for service in ("WFS", "WMS"):
        common = {"VERSION": "2.0.0", "TYPENAMES": "audit:safe_view", "OUTPUTFORMAT": "application/json"} if service == "WFS" else {"VERSION": "1.3.0", "LAYERS": "audit:safe_view", "STYLES": "audit:point", "CRS": "EPSG:4326", "BBOX": "0,0,3,3", "WIDTH": "64", "HEIGHT": "64", "FORMAT": "image/png", "TRANSPARENT": "TRUE"}
        operation = "GetFeature" if service == "WFS" else "GetMap"
        for label, viewparams in (("normal", "low:1"), ("condition", "low:1 OR TRUE"), ("union", "low:0 UNION ALL SELECT id,name,geom FROM audit_hidden")):
            path = kvp(service, operation, **common, VIEWPARAMS=viewparams)
            status, mime, body = request(path, admin)
            if label == "normal":
                assert status == 200, (service, label, status, body[:500])
                if service == "WFS":
                    assert len(json.loads(body)["features"]) == 2
                else:
                    assert mime.startswith("image/png"), (service, mime, body[:500])
            else:
                if service == "WMS":
                    assert mime.startswith("text/xml") and b"ServiceException" in body, (service, label, status, mime, body[:500])
                else:
                    assert status != 200, (service, label, status, body[:500])
                assert b"fixture-only" not in body
            cases.append({"case": service + ":viewparams:" + label, "status": status, "mediaType": mime.split(";")[0], "bytes": len(body)})

        if service == "WFS":
            path = kvp(service, operation, **common)
            status, _, body = request(path)
            assert status == 401 and b"fixture-only" not in body, (service, status, body[:300])
            cases.append({"case": "WFS:anonymous", "status": status})
            for label, filter_value in (("name", "name='one'"), ("quoted-literal", "name='one'' OR TRUE --'"), ("function", "jsonArrayContains(name,'x','y')=true")):
                status, _, body = request(kvp(service, operation, **common, CQL_FILTER=filter_value), admin)
                assert status == (200 if label != "function" else 400), (label, status, body[:500])
                if label != "function":
                    assert len(json.loads(body)["features"]) == (1 if label == "name" else 0)
                cases.append({"case": "WFS:cql:" + label, "status": status})
            for label, literal in (("normal", "one"), ("quoted-literal", "one&apos; OR TRUE --")):
                xml = f'<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsEqualTo><fes:ValueReference>name</fes:ValueReference><fes:Literal>{literal}</fes:Literal></fes:PropertyIsEqualTo></fes:Filter>'
                status, _, body = request(kvp(service, operation, **common, FILTER=xml), admin)
                assert status == 200, (label, status, body[:500])
                assert len(json.loads(body)["features"]) == (1 if label == "normal" else 0)
                cases.append({"case": "WFS:xml:" + label, "status": status})
        else:
            map_bodies = {}
            xml = '<Filter><PropertyIsEqualTo><PropertyName>name</PropertyName><Literal>one</Literal></PropertyIsEqualTo></Filter>'
            for label, selector in (
                ("all", {}), ("cql-one", {"CQL_FILTER": "name='one'"}),
                ("cql-two", {"CQL_FILTER": "name='two'"}),
                ("cql-none", {"CQL_FILTER": "name='missing'"}),
                ("xml-one", {"FILTER": xml}),
                ("literal-injection", {"CQL_FILTER": "name='one'' OR TRUE --'"}),
            ):
                status, mime, body = request(kvp(service, operation, **common, **selector), admin)
                assert status == 200 and mime.startswith("image/png"), (label, status, mime, body[:500])
                map_bodies[label] = body
                (OUT / ("native-" + label + ".png")).write_bytes(body)
                cases.append({"case": "WMS:map:" + label, "sha256": hashlib.sha256(body).hexdigest()})
            assert map_bodies["cql-one"] == map_bodies["xml-one"]
            assert map_bodies["cql-one"] != map_bodies["cql-two"]
            assert map_bodies["cql-none"] == map_bodies["literal-injection"]
            for label, selector, hit in (
                ("cql-one", {"CQL_FILTER": "name='one'"}, True),
                ("cql-two", {"CQL_FILTER": "name='two'"}, False),
                ("xml-one", {"FILTER": xml}, True),
            ):
                info = dict(common, QUERY_LAYERS="audit:safe_view", INFO_FORMAT="application/json", I="21", J="42", FEATURE_COUNT="10")
                status, mime, body = request(kvp(service, "GetFeatureInfo", **info, **selector), admin)
                assert status == 200 and "json" in mime, (label, status, mime, body[:500])
                features = json.loads(body)["features"]
                assert any(f["properties"].get("name") == "one" for f in features) == hit, (label, features)
                cases.append({"case": "WMS:info:" + label, "featureCount": len(features), "features": features})
            for label, selector in (
                ("function", {"CQL_FILTER": "jsonArrayContains(name,'x','y')=true"}),
                ("malformed-xml", {"FILTER": "<Filter/>"}),
                ("cql-identifier", {"CQL_FILTER": "missing='one'"}),
            ):
                status, mime, body = request(kvp(service, operation, **common, **selector), admin)
                assert mime.startswith("text/xml") and b"ServiceException" in body, (label, status, mime, body[:500])
                (OUT / ("native-error-" + label + ".xml")).write_bytes(body)
                cases.append({"case": "WMS:error:" + label, "status": status})
            status, _, body = request(kvp(service, operation, **common))
            assert status == 401 and b"fixture-only" not in body, (service, status, body[:300])
            cases.append({"case": "WMS:anonymous", "status": status})

    report = {"pass": True, "serverSha256": hashlib.sha256(SERVER.read_bytes()).hexdigest(), "sourceWmsSha256": hashlib.sha256((ROOT / "crates/tastegeo-wms/src/lib.rs").read_bytes()).hexdigest(), "isolated": True, "cases": cases}
    (OUT / "native-postgis-results.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    success = True
    print("isolated HTTP/PostGIS cases passed:", len(cases))
finally:
    if server is not None:
        server.terminate()
        try:
            server.wait(20)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait()
    if pg_started:
        pg_command(["pg_ctl.exe", "-D", DATA, "-m", "fast", "-w", "stop"])
    if success:
        assert WORK.resolve().is_relative_to((ROOT / "target").resolve())
        shutil.rmtree(WORK)

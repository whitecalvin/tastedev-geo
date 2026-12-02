"""Run pinned GeoServer 3.x WMS filter requests over an owned PostGIS fixture."""

from pathlib import Path
import base64
import hashlib
import io
import json
import os
import shutil
import socket
import subprocess
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request


OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
WORK = ROOT / "target/wms-filter-reference3-20261123"
assert WORK.resolve().is_relative_to((ROOT / "target").resolve())
assert not WORK.exists()
WORK.mkdir(parents=True)
for name in ("tmp", "jetty-work", "data"):
    (WORK / name).mkdir()
PG = ROOT / "resources/verification/windows-integrated-20261014/vendor/pgsql/bin"
REF = ROOT / "resources/verification/reference3-runtime-20261030"
SOURCE = Path("D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver")
PIN = "43aad8a81dec0d5376ad58f7929b3cac60a7dbbb"
flags = subprocess.CREATE_NO_WINDOW
env = {k: v for k, v in os.environ.items() if not k.startswith(("PG", "POSTGIS", "GEOSERVER", "TASTEGEO"))}
env.update(TEMP=str(WORK / "tmp"), TMP=str(WORK / "tmp"), TMPDIR=str(WORK / "tmp"))


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


pg_port = port()


def pg(args, sql=None, expected=0):
    command = [str(PG / args[0]), *map(str, args[1:])]
    with (WORK / "pg-control.log").open("ab") as log:
        control = args[0] == "pg_ctl.exe"
        result = subprocess.run(command, input=sql.encode() if sql else None, stdout=log if control else subprocess.PIPE, stderr=subprocess.STDOUT if control else subprocess.PIPE, cwd=WORK, env=env, timeout=120, creationflags=flags)
    assert (result.returncode == 0) == (expected == 0), (args[0], result.returncode, result.stderr[:300])
    return result


def psql(sql, user="audit_owner", expected=0):
    return pg(["psql.exe", "-X", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1", "-p", pg_port, "-U", user, "-d", "postgres"], sql, expected)


def call(path, auth=True, method="GET", body=None, mime="application/json"):
    headers = {"Content-Type": mime}
    if auth:
        headers["Authorization"] = "Basic " + base64.b64encode(b"admin:geoserver").decode()
    req = urllib.request.Request(base + path, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return response.status, response.headers.get("Content-Type", ""), response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("Content-Type", ""), error.read()


def rest(path, body, method="POST", mime="application/json"):
    payload = json.dumps(body).encode() if isinstance(body, dict) else body
    result = call(path, method=method, body=payload, mime=mime)
    assert result[0] in (200, 201), (path, result[0], result[2][:500])


def wms(operation, **params):
    common = dict(SERVICE="WMS", VERSION="1.3.0", REQUEST=operation, LAYERS="audit:audit_rows", STYLES="audit_point_filter", CRS="EPSG:4326", BBOX="0,0,3,3", WIDTH="64", HEIGHT="64", FORMAT="image/png", TRANSPARENT="TRUE")
    common.update(params)
    return call("/wms?" + urllib.parse.urlencode(common))


pg_running = False
server = None
success = False
cases = []
try:
    pg(["initdb.exe", "-D", WORK / "postgres", "-U", "audit_owner", "-A", "trust", "--encoding=UTF8", "--locale=C"])
    pg(["pg_ctl.exe", "-D", WORK / "postgres", "-o", f"-p {pg_port} -h 127.0.0.1", "-l", WORK / "postgres.log", "-w", "start"])
    pg_running = True
    psql("""CREATE EXTENSION postgis;
CREATE ROLE audit_read LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;
CREATE TABLE audit_rows(id integer PRIMARY KEY, name text, geom geometry(Point,4326));
INSERT INTO audit_rows VALUES(1,'one',ST_SetSRID(ST_MakePoint(1,1),4326)),(2,'two',ST_SetSRID(ST_MakePoint(2,2),4326));
CREATE TABLE audit_hidden(id integer PRIMARY KEY, secret text);
INSERT INTO audit_hidden VALUES(99,'fixture-only');
REVOKE ALL ON audit_hidden FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO audit_read;
GRANT SELECT ON audit_rows TO audit_read;""")
    assert psql("SELECT count(*) FROM audit_rows", "audit_read").stdout.strip() == b"2"
    assert psql("SELECT * FROM audit_hidden", "audit_read", 1).returncode != 0
    assert psql("INSERT INTO audit_rows VALUES(3,'bad',NULL)", "audit_read", 1).returncode != 0
    cases.append({"case": "minimum-db-role", "read": True, "hiddenDenied": True, "writeDenied": True})
    print("PostGIS fixture ready", flush=True)

    archive = subprocess.check_output(["git", "-C", str(SOURCE), "archive", PIN + ":data/release"], creationflags=flags)
    print("GeoServer data archive read", len(archive), flush=True)
    data = WORK / "data"
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        for member in tar.getmembers():
            assert (data / member.name).resolve().is_relative_to(data.resolve()) and not member.issym() and not member.islnk()
        tar.extractall(data, filter="data")
    print("GeoServer data extracted", flush=True)
    (data / "security/layers.properties").write_text("*.*.r=ROLE_ADMINISTRATOR\n*.*.w=ROLE_ADMINISTRATOR\nmode=CHALLENGE\n")
    m2 = Path("C:/Users/whitecalvin/.m2/repository")
    jars = list((m2 / "org/eclipse/jetty").rglob("12.1.12/*.jar"))
    jars += [m2 / "jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar", m2 / "org/slf4j/slf4j-api/2.0.18/slf4j-api-2.0.18.jar"]
    java = Path("C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe")
    command = [str(java), "-Xmx1024m", "-Djava.awt.headless=true", "-Djava.io.tmpdir=" + str(WORK / "tmp"), "-DGEOSERVER_DATA_DIR=" + str(data), "-cp", os.pathsep.join(map(str, jars + [REF / "launcher"])), "ReferenceServer", str(REF / "runtime"), str(WORK / "jetty-work"), str(WORK / "port")]
    with (WORK / "reference.log").open("wb") as log:
        server = subprocess.Popen(command, cwd=WORK, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, creationflags=flags)
    print("GeoServer process started", flush=True)
    for _ in range(180):
        assert server.poll() is None, "reference exited"
        try:
            if (WORK / "port").exists():
                base = "http://127.0.0.1:" + (WORK / "port").read_text().strip() + "/geoserver"
                status, _, version = call("/rest/about/version.json")
                if status == 200:
                    assert b"3.1.0-SNAPSHOT" in version
                    break
        except (OSError, TimeoutError):
            pass
        time.sleep(1)
    else:
        raise RuntimeError("GeoServer readiness timeout")
    rest("/rest/workspaces", {"workspace": {"name": "audit"}})
    rest("/rest/namespaces/audit.json", {"namespace": {"prefix": "audit", "uri": "urn:audit"}}, "PUT")
    connection = {"host": "127.0.0.1", "port": str(pg_port), "database": "postgres", "user": "audit_read", "dbtype": "postgis", "schema": "public", "SSL mode": "DISABLE", "validate connections": "true", "min connections": "0", "max connections": "2"}
    rest("/rest/workspaces/audit/datastores", {"dataStore": {"name": "pg", "connectionParameters": connection}})
    rest("/rest/workspaces/audit/datastores/pg/featuretypes", {"featureType": {"name": "audit_rows", "nativeName": "audit_rows", "srs": "EPSG:4326", "enabled": True}})
    style = b'''<?xml version="1.0"?><StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>audit_point_filter</Name><UserStyle><Title>audit_point_filter</Title><FeatureTypeStyle><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name="fill">#ff0000</CssParameter></Fill></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>'''
    rest("/rest/styles?name=audit_point_filter", style, mime="application/vnd.ogc.sld+xml")
    xml = '<Filter><PropertyIsEqualTo><PropertyName>name</PropertyName><Literal>one</Literal></PropertyIsEqualTo></Filter>'
    for label, selector in (("all", {}), ("cql-one", {"CQL_FILTER": "name='one'"}), ("cql-two", {"CQL_FILTER": "name='two'"}), ("cql-none", {"CQL_FILTER": "name='missing'"}), ("xml-one", {"FILTER": xml}), ("literal-injection", {"CQL_FILTER": "name='one'' OR TRUE --'"})):
        status, mime, body = wms("GetMap", **selector)
        cases.append({"case": "map:" + label, "status": status, "mediaType": mime.split(";")[0], "sha256": hashlib.sha256(body).hexdigest(), "bytes": len(body)})
        assert status == 200 and mime.startswith("image/png"), (label, status, mime, body[:400])
        (OUT / ("reference-" + label + ".png")).write_bytes(body)
    for label, selector in (("cql-one", {"CQL_FILTER": "name='one'"}), ("cql-two", {"CQL_FILTER": "name='two'"}), ("xml-one", {"FILTER": xml})):
        status, mime, body = wms("GetFeatureInfo", QUERY_LAYERS="audit:audit_rows", INFO_FORMAT="application/json", I="21", J="42", FEATURE_COUNT="10", **selector)
        cases.append({"case": "info:" + label, "status": status, "mediaType": mime.split(";")[0], "bodySha256": hashlib.sha256(body).hexdigest(), "features": json.loads(body).get("features") if status == 200 and "json" in mime else None})
        assert status == 200 and "json" in mime, (label, status, mime, body[:400])
    for label, selector in (("function", {"CQL_FILTER": "jsonArrayContains(name,'x','y')=true"}), ("malformed-xml", {"FILTER": "<Filter/>"})):
        status, mime, body = wms("GetMap", **selector)
        (OUT / ("reference-error-" + label + ".xml")).write_bytes(body)
        cases.append({"case": "error:" + label, "status": status, "mediaType": mime.split(";")[0], "bodySha256": hashlib.sha256(body).hexdigest(), "bodyPrefix": body[:200].decode(errors="replace")})
    anonymous_path = "/wms?" + urllib.parse.urlencode(dict(SERVICE="WMS", VERSION="1.3.0", REQUEST="GetMap", LAYERS="audit:audit_rows", STYLES="audit_point_filter", CRS="EPSG:4326", BBOX="0,0,3,3", WIDTH="64", HEIGHT="64", FORMAT="image/png"))
    status, mime, body = call(anonymous_path, auth=False)
    cases.append({"case": "anonymous", "status": status, "mediaType": mime.split(";")[0], "bodySha256": hashlib.sha256(body).hexdigest()})
    assert status == 401 and b"fixture-only" not in body
    (OUT / "reference-postgis-results.json").write_text(json.dumps({"pass": True, "source": "GeoServer 3.1.0-SNAPSHOT/43aad8a", "runtime": "fbf8bbc9", "isolated": True, "cases": cases}, ensure_ascii=False, indent=2) + "\n")
    success = True
    print("isolated reference cases passed", len(cases), flush=True)
finally:
    if server is not None:
        server.terminate()
        try:
            server.wait(30)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait()
    if pg_running:
        pg(["pg_ctl.exe", "-D", WORK / "postgres", "-m", "fast", "-w", "stop"])
    if success:
        shutil.rmtree(WORK)

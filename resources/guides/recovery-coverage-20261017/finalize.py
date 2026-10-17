"""Seal source-bound development evidence without starting any service or build."""
import base64
import hashlib
import json
import re
import shutil
import subprocess
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
GUIDE = Path(__file__).resolve().parent
RAW = ROOT / "resources/verification/recovery-coverage-20261017"
OLD = ROOT / "resources/guides/restore-consistency-20261017"


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(name, value):
    (GUIDE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def sha(path):
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1048576), b""):
            value.update(chunk)
    return value.hexdigest()


def entries(base, paths):
    return [{"base": str(base), "path": p.relative_to(base).as_posix(), "bytes": p.stat().st_size, "sha256": sha(p)} for p in sorted(paths) if p.is_file()]


def totals(name):
    text = (RAW / (name + ".log")).read_text(encoding="utf-8", errors="replace")
    assert read(RAW / (name + ".json"))["exit"] == 0, name
    rows = [tuple(map(int, m)) for m in re.findall(r"test result: ok\. (\d+) passed; \d+ failed; (\d+) ignored", text)]
    return {"pass": sum(a for a, b in rows), "ignored": sum(b for a, b in rows)}


prior = read(OLD / "record-verification.json")
for name, expected in prior["manifestSha256"].items():
    assert sha(OLD / name) == expected, name
preserved = {}
for name in ["artifact-manifest.json", "evidence-manifest.json", "harness-inputs.json"]:
    rows = read(OLD / name)
    for row in rows:
        path = Path(row["base"]) / row["path"] if "base" in row else OLD / row["path"]
        assert sha(path) == row["sha256"], str(path)
    preserved[name] = len(rows)
assert subprocess.run(["git", "diff", "--quiet", "HEAD", "--", str(OLD)], cwd=ROOT).returncode == 0
write("prior-preservation.json", {"pass": True, "sealedManifests": 6, "unchanged": preserved, "priorTrackedGuideUnchanged": True})

sources = read(GUIDE / "source-inputs.json")
for row in sources:
    assert sha(ROOT / row["path"]) == row["sha256"], row["path"]

gates = []
logs = []
for path in sorted(RAW.glob("*.json")):
    record = read(path)
    if not isinstance(record, dict) or not {"name", "file", "args", "exit", "sha256"} <= record.keys():
        continue
    log = RAW / (record["name"] + ".log")
    assert sha(log) == record["sha256"], log.name
    for snapshot in record.get("snapshots", []):
        assert sha(Path(snapshot["target"])) == snapshot["sha256"]
    gates.append(record)
    logs.append({"base": str(RAW), "path": log.name, "sha256": sha(log), "base64": base64.b64encode(log.read_bytes()).decode("ascii")})
write("gates.json", gates)
write("gate-records.json", logs)

for name in ["browser-results.json", "database-outcomes.json", "ui-export.json", "processes.json", "processes-first.json", "shutdown.json", "business-state.json"]:
    shutil.copy2(RAW / name, GUIDE / name)
for path in RAW.glob("*.png"):
    shutil.copy2(path, GUIDE / path.name)
results = read(RAW / "browser-results.json")
assert len(results) == 12 and all(row["pass"] for row in results)
outcomes = read(RAW / "database-outcomes.json")
assert outcomes["pointRows"] == "1" and outcomes["receiptRows"] == "0" and outcomes["activeRecoveryLocks"] == "0"
assert outcomes["preserved"] == "preserved:SRID=4326;POINT(127 37)"
assert outcomes["phase"] == "needs_verification"
assert read(RAW / "shutdown.json")["pass"]
processes = read(RAW / "processes.json")
assert processes["nativeSha256"] == read(RAW / "processes-first.json")["nativeSha256"]
assert processes["adminEntrySha256"] == read(RAW / "processes-first.json")["adminEntrySha256"]
native = RAW / "payload/tastegeo-server.exe"
assert sha(native) == processes["nativeSha256"]
build = ROOT / "apps/admin/.runtime/recovery-coverage-20261017"
build_id = (build / "BUILD_ID").read_text().strip()
artifacts = entries(RAW / "payload", (RAW / "payload").rglob("*"))
artifacts += entries(build / "standalone", (build / "standalone").rglob("*"))
artifacts += entries(build, [build / "BUILD_ID"])
pg = ROOT / "resources/verification/windows-integrated-20261014/vendor/pgsql/bin"
artifacts += entries(pg, [pg / n for n in ["postgres.exe", "psql.exe", "pg_ctl.exe", "pg_dump.exe"]])
write("artifact-manifest.json", artifacts)
evidence = entries(RAW, [p for p in RAW.iterdir() if p.is_file()])
write("evidence-manifest.json", evidence)
harness = [{"path": p.name, "sha256": sha(p)} for p in sorted(GUIDE.iterdir()) if p.suffix in [".mjs", ".py", ".ps1", ".sql", ".rs"]]
write("harness-inputs.json", harness)
env_inputs = [{"path": p.relative_to(ROOT).as_posix(), "sha256": sha(p)} for p in [ROOT / ".env", ROOT / "apps/admin/.env", ROOT / "apps/admin/.env.local", ROOT / "apps/admin/.env.production"] if p.is_file()]
write("environment-contract.json", {"buildEnvironmentFileHashesOnly": env_inputs, "runtimeAmbientProductDatabaseIdpVariablesRemoved": True, "runtimePorts": [3307, 6908, 6909, 5589], "roles": ["geo_coverage_owner", "geo_coverage_app"], "rustc": subprocess.check_output(["rustc", "--version"], cwd=ROOT, text=True).strip(), "cargo": subprocess.check_output(["cargo", "--version"], cwd=ROOT, text=True).strip(), "node": subprocess.check_output(["node", "--version"], text=True).strip(), "operationalDataUsed": False})
debug_server = totals("native-debug-async-gate")
release_server = totals("native-release-async-gate")
other = totals("rust-debug-remainder")
assert debug_server == release_server == {"pass": 260, "ignored": 8}
assert other == {"pass": 748, "ignored": 20}
assert totals("native-recovery-debug-final")["pass"] == 2
assert totals("native-coverage-debug-ready")["pass"] == 5
for name in ["server-clippy-ready", "rust-clippy-remainder", "native-build-ready", "admin-hardlink-retry", "admin-server-tests", "admin-lint", "admin-build", "business-resume-ui"]:
    assert read(RAW / (name + ".json"))["exit"] == 0, name
write("checkpoint.json", {"status": "DEV_VERIFIED_RECOVERY_TARGET_COVERAGE", "baseline": "6dd4e05f2aec410fc58042799801aba4e70a2a56", "version": "0.2.11", "uncommitted": True, "at": datetime.now(timezone.utc).isoformat(), "nativeSha256": sha(native), "adminBuildId": build_id, "debug": {"pass": 1008, "ignored": 28}, "release": {"pass": 1008, "ignored": 28}, "finalDebugScopedCases": 7, "adminDistinctCases": 266, "actualCases": 12, "reuse": "Other workspace Release cases reuse the successful full workspace run. Final Server Release replaces its older version. Debug broad gates precede lint-only broker extraction; final scoped recovery cases and exact-production browser cases verify final broker inputs.", "shutdown": read(RAW / "shutdown.json"), "next": "User review / explicit commit and push; independent QA remains separate."})

texts = []
for path in GUIDE.iterdir():
    if path.is_file() and path.suffix != ".png":
        value = path.read_text(encoding="utf-8-sig")
        assert all(line.rstrip() == line for line in value.splitlines()), path.name
        texts.append(path.name)
for args in [["git", "diff", "--check"], ["git", "diff", "--cached", "--check"]]:
    assert subprocess.run(args, cwd=ROOT).returncode == 0
seal_names = ["source-inputs.json", "artifact-manifest.json", "evidence-manifest.json", "harness-inputs.json", "gates.json", "gate-records.json"]
write("record-verification.json", {"pass": True, "sources": len(sources), "artifacts": len(artifacts), "evidence": len(evidence), "harness": len(harness), "gates": len(gates), "actualCases": 12, "newGuideTextWhitespaceFiles": len(texts), "priorPreservation": preserved, "manifestSha256": {name: sha(GUIDE / name) for name in seal_names}, "at": datetime.now(timezone.utc).isoformat()})
for name in seal_names:
    read(GUIDE / name)
print(json.dumps({"pass": True, "nativeSha256": sha(native), "adminBuildId": build_id, "sources": len(sources), "artifacts": len(artifacts), "evidence": len(evidence), "gates": len(gates)}))

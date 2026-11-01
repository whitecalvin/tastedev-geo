"""Source-bound product gap map. No server, build, Git checkout or migration is run."""
import argparse
import csv
import hashlib
import json
import re
import subprocess
from collections import Counter
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
SHA = re.compile(r"^[a-f0-9]{40}$")
STATES = {"unanalyzed", "not_implemented", "partial", "verification_pending", "verified", "externally_blocked"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(root, *args, data=None):
    return subprocess.run(["git", "-C", str(root), *args], input=data, check=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout


def reference_snapshot(source, scope):
    ref = scope["reference"]["commit"]
    if not SHA.fullmatch(ref):
        raise ValueError("Reference must be an exact commit")
    if git(source, "rev-parse", ref + "^{commit}").decode().strip() != ref:
        raise ValueError("Reference commit mismatch")
    tree = {}
    for item in git(source, "ls-tree", "-rz", "--full-tree", ref).split(b"\0"):
        if not item:
            continue
        meta, name = item.split(b"\t", 1)
        mode, kind, blob = meta.decode().split()
        if kind == "blob" and mode in ("100644", "100755"):
            tree[name.decode()] = blob
    selected = sorted(p for p in tree if p in ("src/pom.xml", "src/extension/pom.xml", "src/community/pom.xml")
                      or (p.endswith("Controller.java") and "/src/main/java/" in p))
    batch = git(source, "cat-file", "--batch", data="".join(tree[p] + "\n" for p in selected).encode())
    texts, cursor = {}, 0
    for p in selected:
        end = batch.index(b"\n", cursor)
        blob, kind, size = batch[cursor:end].decode().split()
        if blob != tree[p] or kind != "blob":
            raise ValueError("Git object identity mismatch")
        cursor = end + 1
        contents = batch[cursor:cursor + int(size)]
        texts[p] = contents.decode("utf-8-sig")
        cursor += int(size) + 1
    pom = ET.fromstring(texts["src/pom.xml"])
    version = pom.find("{*}version").text
    if version != scope["reference"]["version"]:
        raise ValueError("Pinned source version mismatch")
    modules = set()
    for name in ("src/pom.xml", "src/extension/pom.xml", "src/community/pom.xml"):
        if name not in texts:
            continue
        parent = str(Path(name).parent).replace("\\", "/")
        for module in ET.fromstring(texts[name]).findall(".//{*}module"):
            modules.add(parent + "/" + module.text.strip())
    return {"commit": ref, "version": version, "tree": tree, "texts": texts, "modules": sorted(modules)}


def stage_for(row):
    fid = row["feature_id"]
    if row["profile"] != "core":
        return "E"
    if fid == "MIG-001":
        return "D"
    if fid.startswith("REST") or fid == "WFS-004":
        return "C"
    if row["category"] == "Module":
        logical = {name.removeprefix("tastegeo-") for name in row["rust_crate"].split(";")}
        if logical & {"server", "catalog", "config", "security", "ogc-common"}:
            return "A"
        if "rest-api" in logical:
            return "C"
    if fid.startswith(("CAT", "SEC", "OWS", "STORE", "PLUGIN")):
        return "A"
    return "B"


def java_mappings(text):
    """Annotation candidates, including arrays/nesting; not resolved endpoint contracts."""
    for match in re.finditer(r"@(RequestMapping|GetMapping|PostMapping|PutMapping|DeleteMapping|PatchMapping)\b", text):
        cursor = match.end()
        while cursor < len(text) and text[cursor].isspace():
            cursor += 1
        if cursor == len(text) or text[cursor] != "(":
            yield match[1], "", text.count("\n", 0, match.start()) + 1
            continue
        start = cursor + 1
        depth, quoted, escaped = 1, False, False
        cursor += 1
        while cursor < len(text) and depth:
            char = text[cursor]
            if quoted:
                if escaped:
                    escaped = False
                elif char == "\\":
                    escaped = True
                elif char == '"':
                    quoted = False
            elif char == '"':
                quoted = True
            elif char == "(":
                depth += 1
            elif char == ")":
                depth -= 1
            cursor += 1
        if depth:
            raise ValueError("Unbalanced Java mapping candidate")
        yield match[1], " ".join(text[start:cursor - 1].split()), text.count("\n", 0, match.start()) + 1


def local_input(root, name):
    path = root / name
    if Path(name).is_absolute() or not path.resolve().is_relative_to(root.resolve()):
        raise ValueError("Evidence path escapes project")
    return path


def verify_receipt(root, finding, reference):
    name = finding.get("receipt")
    if not name or not local_input(root, name).is_file():
        return {"status": "pending"}
    record = json.loads(local_input(root, name).read_text(encoding="utf-8"))
    if record.get("findingId") != finding["id"] or not record.get("inputs") or not record.get("outputs"):
        return {"status": "invalidated", "reason": "Incomplete verification receipt"}
    evidence_reference = record.get("reference")
    if (not isinstance(reference, dict)
            or not isinstance(reference.get("version"), str) or not reference["version"]
            or not isinstance(reference.get("commit"), str) or not SHA.fullmatch(reference["commit"])
            or not isinstance(evidence_reference, dict)
            or any(evidence_reference.get(k) != reference[k] for k in ("version", "commit"))):
        return {"status": "invalidated", "reason": "Reference version or commit mismatch"}
    if "binding" in evidence_reference or "bindingSha256" in evidence_reference:
        binding_name = evidence_reference.get("binding")
        expected = evidence_reference.get("bindingSha256")
        if (not isinstance(binding_name, str) or not binding_name
                or not isinstance(expected, str) or not re.fullmatch(r"[a-f0-9]{64}", expected)):
            return {"status": "invalidated", "reason": "Reference binding is incomplete"}
        binding = local_input(root, binding_name)
        if not binding.is_file() or digest(binding.read_bytes()) != expected:
            return {"status": "invalidated", "reason": "Reference binding hash mismatch"}
    changed = []
    for path, expected in {**record["inputs"], **record["outputs"]}.items():
        file = local_input(root, path)
        if not file.is_file() or digest(file.read_bytes()) != expected:
            changed.append(path)
    required = {"live-http", "admin-tests", "admin-lint", "admin-production-build"}
    additional = finding.get("requiredGates", [])
    if not isinstance(additional, list) or any(not isinstance(name, str) or not name for name in additional):
        raise ValueError("Invalid required verification gates")
    required.update(additional)
    if not required <= {g["name"] for g in record.get("gates", []) if g.get("exit") == 0}:
        return {"status": "invalidated", "reason": "Required gates missing"}
    return {"status": "invalidated" if changed else "dev_verified_bound", "changed": changed, "receipt": name}


def evidence_bindings(root, candidates):
    output = []
    for candidate in candidates:
        path = local_input(root, candidate["path"])
        if not path.is_file():
            output.append({**candidate, "status": "missing"})
            continue
        record = json.loads(path.read_text(encoding="utf-8-sig"))
        inputs = {}
        for key in ("source", "adminSource", "nativeSource", "inputs"):
            if isinstance(record.get(key), dict):
                inputs.update({p: h for p, h in record[key].items() if isinstance(h, str) and re.fullmatch(r"[a-f0-9]{64}", h)})
        matched, changed, missing = [], [], []
        for name, expected in sorted(inputs.items()):
            source = local_input(root, name)
            if not source.is_file():
                missing.append(name)
            elif digest(source.read_bytes()) == expected:
                matched.append(name)
            else:
                changed.append(name)
        output.append({**candidate, "manifestSha256": digest(path.read_bytes()), "matched": len(matched),
                       "changed": changed, "missing": missing, "status": "input-review-only",
                       "reuse": "No test reuse asserted; artifact, fixture, environment and toolchain binding still required."})
    return output


def build_report(root, rows, scope, snapshot):
    ids = [row["feature_id"] for row in rows]
    if len(ids) != len(set(ids)):
        raise ValueError("Duplicate inventory feature IDs")
    known = set(ids)
    findings = scope["findings"]
    for finding in findings:
        if not set(finding["features"]) <= known:
            raise ValueError("Finding refers to unknown feature")
    units = {f["id"]: verify_receipt(root, f, scope["reference"]) for f in findings}
    assessments = {}
    for review in scope.get("assessments", []):
        if review["id"] in assessments or review["id"].removeprefix("ASSESS-") not in known:
            raise ValueError("Invalid assessment ID")
        if not review.get("findingIds") or not set(review["findingIds"] + review["remainingFindings"]) <= units.keys():
            raise ValueError("Assessment findings are unresolved")
        path = local_input(root, review["path"])
        bound = path.is_file() and digest(path.read_bytes()) == review["sha256"]
        bound = bound and all(units[f]["status"] == "dev_verified_bound" for f in review["findingIds"])
        reference_matches = False
        evidence_reference = None
        if bound:
            try:
                record = json.loads(path.read_text(encoding="utf-8-sig"))
                evidence_reference = record.get("reference")
                reference_matches = isinstance(evidence_reference, dict) and all(
                    evidence_reference.get(k) == scope["reference"][k] for k in ("version", "commit"))
            except (ValueError, AttributeError):
                bound = False
        status = "invalidated" if not bound else "reviewed_partial_bound" if reference_matches else "reference_revalidation_required"
        assessments[review["id"]] = {**review, "status": status,
                                      "evidenceReference": evidence_reference,
                                      "activeReference": {k: scope["reference"][k] for k in ("version", "commit")}}
    tree, texts = snapshot["tree"], snapshot["texts"]
    features, mapped_modules, mapped_controllers = [], set(), set()
    for row in sorted(rows, key=lambda r: r["feature_id"]):
        fid = row["feature_id"]
        roots = row["java_evidence"].split(";")
        exact = [p for p in roots if p in tree]
        prefixes = [p for p in roots if p.startswith("src/") and not p.endswith(".java") and "*" not in p]
        java_files = sorted(p for p in tree if p in exact or any(p.startswith(prefix + "/") for prefix in prefixes))
        if row["category"] == "Module":
            mapped_modules.update(roots)
        if row["category"] == "REST controller":
            mapped_controllers.update(exact)
        requested = [p if p.startswith("tastegeo-") else "tastegeo-" + p for p in row["rust_crate"].split(";") if p != "unassigned"]
        crates = ["crates/" + p for p in requested if (root / "crates" / p / "Cargo.toml").is_file()]
        workflows = [{**flow, "paths": [p for p in flow["paths"] if (root / p).exists()],
                      "missingPaths": [p for p in flow["paths"] if not (root / p).exists()]} for flow in scope["workflows"] if fid in flow["features"]]
        deps, unresolved = set(), []
        for token in row["dependencies"].split(","):
            token = token.strip()
            if token not in scope["foundationGroups"]:
                unresolved.append(token)
            else:
                deps.update(scope["foundationGroups"][token])
        # These are candidate implementation paths, not a claim of semantic equivalence.
        observed = [f["id"] for f in findings if fid in f["features"] and units[f["id"]]["status"] == "dev_verified_bound"]
        state = "partial" if observed else "unanalyzed"
        features.append({"id": fid, "name": row["name"], "profile": row["profile"], "stage": stage_for(row),
                         "status": state, "compatibility": row["compatibility"], "legacyStatus": row["status"],
                         "javaRoots": roots, "javaFileCount": len(java_files), "javaObjects": {p: tree[p] for p in exact},
                         "referenceGap": None if java_files else "No exact reference source match; source/GeoTools contract decomposition required.",
                         "rustCandidates": crates, "missingRustCandidates": sorted(set(requested) - {Path(p).name for p in crates}),
                         "workflows": workflows, "dependencyFeatures": sorted(deps - {fid}), "unresolvedDependencies": unresolved,
                         "checks": row["test_method"].split(";", 1)[0].split(","),
                         "observedContractIds": observed,
                         "historicalClaims": row["test_method"], "currentVerification": "not_attested",
                         "referenceVerification": "revalidation_required" if assessments.get("ASSESS-" + fid, {}).get("status") == "reference_revalidation_required" else "not_attested",
                         "nextAction": "Extract observable requests/configuration, bind implementation and scenario evidence; do not mark aggregate complete."})
    # Add source discoveries with path-derived IDs, preserving every legacy ID.
    discoveries = []
    for module in snapshot["modules"]:
        if module not in mapped_modules:
            discoveries.append({"id": "JAVA-MODULE-" + digest(module.encode())[:12], "path": module,
                                "kind": "module", "stage": "E" if "/community/" in module or "/extension/" in module else "A",
                                "status": "unanalyzed", "nextAction": "Decompose module behavior; locate Rust and Admin implementation."})
    contracts = []
    for p, text in texts.items():
        if not p.endswith("Controller.java"):
            continue
        if p not in mapped_controllers:
            discoveries.append({"id": "JAVA-REST-" + digest(p.encode())[:12], "path": p, "kind": "controller",
                                "stage": "E" if "/community/" in p or "/extension/" in p else "C", "status": "unanalyzed",
                                "nextAction": "Resolve class/inherited mappings and bind each public operation."})
        for annotation, expression, line in java_mappings(text):
            contracts.append({"id": "JAVA-OP-" + digest((p + ":" + str(line)).encode())[:16], "source": p, "blob": tree[p],
                              "line": line, "annotation": annotation, "mappingExpression": expression,
                              "status": "unanalyzed", "binding": "candidate-only; resolve inherited/class mappings before execution"})
    by_id = {f["id"]: f for f in features}
    cycles = []
    for f in features:
        for other in f["dependencyFeatures"]:
            if other not in by_id:
                raise ValueError("Unresolved dependency feature")
            if f["id"] in by_id[other]["dependencyFeatures"] and f["id"] < other:
                cycles.append([f["id"], other])
    backlog = [{"id": f["id"], "stage": f["stage"], "risk": f["risk"], "kind": "confirmed-finding",
                "dependsOn": f["dependsOn"], "action": f["summary"], "acceptance": f["acceptance"],
                "status": units[f["id"]]["status"]} for f in findings]
    backlog += [{"id": "ASSESS-" + f["id"], "stage": f["stage"], "risk": 1 if f["stage"] == "A" else 3,
                 "kind": "contract-assessment", "dependsOn": [x["id"] for x in findings if x["stage"] == "A"] if f["stage"] == "A" else ["STAGE-" + d for d in scope["stages"][ord(f["stage"]) - ord("A")]["dependsOn"]],
                 "action": f["nextAction"]} for f in features]
    for task in backlog:
        if task["id"] in assessments:
            task.update(assessment=assessments[task["id"]], status=assessments[task["id"]]["status"])
            # A bounded review can identify future work; that work must not block the review itself.
            task["dependsOn"] = assessments[task["id"]]["findingIds"]
    backlog += [{"id": "ASSESS-" + d["id"], "stage": d["stage"], "risk": 3, "kind": "new-discovery",
                 "dependsOn": ["STAGE-" + s for s in scope["stages"][ord(d["stage"]) - ord("A")]["dependsOn"]],
                 "action": d["nextAction"]} for d in discoveries]
    backlog.sort(key=lambda b: (b["stage"], b["risk"], -sum(b["id"].removeprefix("ASSESS-") in f["dependencyFeatures"] for f in features), b["id"]))
    native_manifest = json.loads((root / "docs/feature-inventory.json").read_text(encoding="utf-8-sig"))
    owned = {c for f in native_manifest["features"] for c in f["crates"]}
    actual = {p.name for p in (root / "crates").iterdir() if (p / "Cargo.toml").is_file()}
    for crate in sorted(actual - owned):
        discoveries.append({"id": "NATIVE-UNOWNED-" + crate.removeprefix("tastegeo-").upper(), "path": "crates/" + crate,
                            "kind": "native-ownership", "stage": "A", "status": "unanalyzed",
                            "nextAction": "Bind native crate to canonical feature ownership and behavior contracts."})
    for crate in sorted(actual - owned):
        backlog.insert(0, {"id": "ASSESS-NATIVE-UNOWNED-" + crate.removeprefix("tastegeo-").upper(), "stage": "A", "risk": 1,
                           "kind": "native-ownership", "dependsOn": [], "action": "Bind ownership for " + crate})
    prerequisite = scope.get("referencePrerequisite")
    if prerequisite:
        if prerequisite not in {task["id"] for task in backlog}:
            raise ValueError("Unknown reference prerequisite")
        for task in backlog:
            if task["id"] != prerequisite and task.get("status") not in {"dev_verified_bound", "reviewed_partial_bound"}:
                task["dependsOn"] = sorted(set(task["dependsOn"]) | {prerequisite})
    for stage in scope["stages"]:
        dependencies = [task["id"] for task in backlog if task["stage"] == stage["id"]]
        dependencies += ["STAGE-" + s for s in stage["dependsOn"]]
        backlog.append({"id": "STAGE-" + stage["id"], "stage": stage["id"], "risk": 9, "kind": "stage-acceptance",
                        "dependsOn": dependencies, "status": "pending",
                        "action": "Accept every observable contract and required workflow in " + stage["name"] + "; discovery and source presence cannot release this gate."})
    completed = {b["id"] for b in backlog if b.get("status") in {"dev_verified_bound", "reviewed_partial_bound"}}
    for task in backlog:
        task["blockedBy"] = sorted(set(task["dependsOn"]) - completed)
        task["executable"] = task["id"] not in completed and not task["blockedBy"]
    backlog.sort(key=lambda b: (b["id"] in completed, not b["executable"], b["stage"], b["risk"], -sum(b["id"].removeprefix("ASSESS-") in f["dependencyFeatures"] for f in features), b["id"]))
    tasks = {task["id"] for task in backlog}
    if len(tasks) != len(backlog) or any(not set(task["dependsOn"]) <= tasks for task in backlog):
        raise ValueError("Backlog IDs are duplicate or dependencies are unresolved")
    graph = {task["id"]: task["dependsOn"] for task in backlog}
    visited, visiting = set(), set()
    def visit(task):
        if task in visiting:
            raise ValueError("Backlog dependency cycle")
        if task in visited:
            return
        visiting.add(task)
        for dependency in graph[task]:
            visit(dependency)
        visiting.remove(task)
        visited.add(task)
    for task in graph:
        visit(task)
    return {"schemaVersion": 1, "overallComplete": False, "releaseEvidence": False,
            "reference": {k: snapshot[k] for k in ("version", "commit")},
            "legacyCounts": dict(Counter(f["profile"] for f in features)), "features": features,
            "newDiscoveries": discoveries, "javaOperationCandidates": contracts, "backlog": backlog,
            "stages": scope["stages"], "mutualDependencyGroups": cycles,
            "implementationUnits": units, "evidenceCandidates": evidence_bindings(root, scope.get("evidenceCandidates", [])),
            "dependencyPolicy": "Mutual catalog/security foundations are reviewed together; stage gates are not released by one feature passing.",
            "nativeOwnership": native_manifest["features"],
            "evidencePolicy": "No historical test is reused until its source, artifact, environment and inputs are bound. Existence or a PASS label alone never attests a feature.",
            "inputs": {p: digest((root / p).read_bytes()) for p in ["docs/compatibility/feature-inventory.csv", "docs/compatibility/product-scope.json", "docs/feature-inventory.json", "tools/product_roadmap.py"]}}


def render(report):
    lines = ["# TASTEGEO 전체 격차 지도와 실행 백로그", "", "Generated by tools/product_roadmap.py; do not edit this report manually.", "",
             f"Reference: GeoServer {report['reference']['version']} / `{report['reference']['commit']}`.",
             "전체 완료: 아니오. 발견·소스 존재·과거 성공은 현재 검증 완료가 아닙니다. 완료율을 산출하지 않습니다.", "",
             "로컬 개발 게이트와 활성 기준 버전의 호환성은 별개입니다. 다른 버전 또는 커밋의 비교 결과는 활성 기준으로 재검증해야 합니다.", "",
             "## 집계", "", f"Legacy discovery rows: {len(report['features'])}; profiles: {report['legacyCounts']}.",
             f"Additional source discoveries: {len(report['newDiscoveries'])}; Java mapping candidates: {len(report['javaOperationCandidates'])}.",
             "Java annotations are candidates, not resolved endpoint contracts. Extension/community remain required for final completion.", "",
             "## 단계별 종료 조건", "", "A 공통 대상·권한·오류·저장 계약 → B 동일 요청 조회·표현 → C 관리·편집 업무 → D 전환·복구·운영 → E 모든 확장·community → F 동일 후보 통합 인수.",
             "외부 인수·공식 시험 승인은 별도이며 설치·패키징은 사용자 담당입니다. 의존성 순환은 공통 기반 묶음으로 검토합니다.", "",
             "## 실행 순서", "", "| 순서 | ID | 단계 | 종류 | 상태 | 작업 |", "|---|---|---|---|---|---|"]
    for index, task in enumerate(report["backlog"], 1):
        lines.append(f"| {index} | {task['id']} | {task['stage']} | {task['kind']} | {task.get('status', 'pending')} | {task['action'].replace('|', '/')} |")
    lines += ["", "## 전체 기존 항목", "", "| ID | 단계 | 상태 | 호환 수준(기존) | Java 파일 | Rust 후보 | 근거 |", "|---|---|---|---|---|---|---|"]
    for f in report["features"]:
        label = {"unanalyzed": "미분석", "partial": "부분 구현"}[f['status']]
        lines.append(f"| {f['id']} | {f['stage']} | {label} | {f['compatibility']} | {f['javaFileCount']} | {', '.join(f['rustCandidates']) or 'unbound'} | not_attested |")
    lines += ["", "Detailed Java objects, mapping expressions, Admin workflows, dependencies, native ownership and pending checks are in product-roadmap.json.", ""]
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=ROOT / "docs/compatibility")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    scope = json.loads((ROOT / "docs/compatibility/product-scope.json").read_text(encoding="utf-8"))
    with (ROOT / "docs/compatibility/feature-inventory.csv").open(encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f))
    report = build_report(ROOT, rows, scope, reference_snapshot(args.source, scope))
    names = git(ROOT, "ls-files", "--cached", "--others", "--exclude-standard", "--", "crates", "apps/admin", "packaging/sample-data", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml").decode().splitlines()
    names = sorted(set(name for name in names if "/.env" not in name and (ROOT / name).is_file()))
    snapshot = {"baselineCommit": scope.get("candidateBaselineCommit"),
                "files": {name: digest((ROOT / name).read_bytes()) for name in names}}
    snapshot_text = json.dumps(snapshot, ensure_ascii=False, indent=2) + "\n"
    report["candidate"] = {"baselineCommit": snapshot["baselineCommit"], "sourceSnapshotSha256": digest(snapshot_text.encode()),
                           "sourceSnapshot": "docs/compatibility/product-source-snapshot.json", "files": len(names),
                           "samples": sum(name.startswith("packaging/sample-data/") for name in names)}
    outputs = {"product-roadmap.json": json.dumps(report, ensure_ascii=False, indent=2) + "\n", "product-roadmap.md": render(report),
               "product-source-snapshot.json": snapshot_text}
    if args.check:
        for name, text in outputs.items():
            if (args.output / name).read_text(encoding="utf-8") != text:
                raise ValueError("Roadmap is stale: " + name)
    else:
        args.output.mkdir(parents=True, exist_ok=True)
        for name, text in outputs.items():
            (args.output / name).write_text(text, encoding="utf-8", newline="")
    print(json.dumps({"features": len(rows), "discoveries": len(report["newDiscoveries"]), "operationCandidates": len(report["javaOperationCandidates"]), "overallComplete": False}))


if __name__ == "__main__":
    main()

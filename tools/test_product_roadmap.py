"""Isolated regression checks for coverage and conservative completion reporting."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import product_roadmap as roadmap


class RoadmapTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for path in ["docs/compatibility", "crates/tastegeo-security"]:
            (self.root / path).mkdir(parents=True)
        (self.root / "crates/tastegeo-security/Cargo.toml").write_text('[package]\nname="tastegeo-security"\n')
        for path in ["docs/compatibility/feature-inventory.csv", "docs/compatibility/product-scope.json", "tools/product_roadmap.py"]:
            p = self.root / path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text("fixture")
        (self.root / "docs/feature-inventory.json").write_text(json.dumps({"features": [{"id": "SECURITY-001", "crates": ["tastegeo-security"]}]}))
        self.scope = {"reference": {"version": "2.27.1", "commit": "a" * 40}, "findings": [], "workflows": [],
                      "foundationGroups": {"security": ["SEC-001"]}, "stages": [{"id": c, "name": "Stage " + c, "dependsOn": []} for c in "ABCDEF"]}
        self.row = {"feature_id": "SEC-001", "profile": "core", "name": "Security", "category": "Security",
                    "java_evidence": "src/security", "rust_crate": "security", "dependencies": "security", "compatibility": "partial",
                    "status": "verified", "test_method": "unit,differential; a historical success claim"}
        self.snapshot = {"version": "2.27.1", "commit": "a" * 40, "tree": {"src/security/Main.java": "b" * 40}, "texts": {}, "modules": []}

    def build(self, rows=None):
        return roadmap.build_report(self.root, rows or [self.row], self.scope, self.snapshot)

    def test_module_stage_is_stable_for_inventory_crate_aliases(self):
        row = {**self.row, "feature_id": "MOD-CORE-005", "category": "Module"}
        for names, expected in [
            ("server;catalog;config", "A"),
            ("tastegeo-server;tastegeo-catalog;tastegeo-config", "A"),
            ("tastegeo-security", "A"),
            ("tastegeo-ogc-common", "A"),
            ("rest-api;wcs", "C"),
            ("tastegeo-rest-api;tastegeo-wcs", "C"),
            ("unassigned", "B"),
        ]:
            with self.subTest(crates=names):
                self.assertEqual(roadmap.stage_for({**row, "rust_crate": names}), expected)
        self.assertEqual(roadmap.stage_for({**row, "profile": "extension"}), "E")

    def test_historical_verified_and_source_presence_never_attest_current_behavior(self):
        report = self.build()
        self.assertFalse(report["overallComplete"])
        self.assertFalse(report["releaseEvidence"])
        self.assertEqual(report["features"][0]["status"], "unanalyzed")
        self.assertEqual(report["features"][0]["currentVerification"], "not_attested")
        self.assertEqual(report["features"][0]["rustCandidates"], ["crates/tastegeo-security"])

    def test_every_legacy_id_survives_including_unbound_community(self):
        extra = {**self.row, "feature_id": "MOD-COM-001", "profile": "future", "rust_crate": "unassigned"}
        report = self.build([self.row, extra])
        self.assertEqual({f["id"] for f in report["features"]}, {"SEC-001", "MOD-COM-001"})
        community = next(f for f in report["features"] if f["id"] == "MOD-COM-001")
        self.assertEqual((community["stage"], community["status"]), ("E", "unanalyzed"))
        self.assertIn("ASSESS-MOD-COM-001", [b["id"] for b in report["backlog"]])

    def test_new_source_discoveries_have_stable_path_ids(self):
        self.snapshot["modules"] = ["src/community/new-module"]
        one = self.build()["newDiscoveries"][0]
        self.snapshot["modules"].insert(0, "src/community/another-module")
        two = next(d for d in self.build()["newDiscoveries"] if d["path"] == one["path"])
        self.assertEqual(one["id"], two["id"])

    def test_duplicate_legacy_ids_and_unknown_finding_targets_fail(self):
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            self.build([self.row, self.row])
        self.scope["findings"] = [{"features": ["MISSING"]}]
        with self.assertRaisesRegex(ValueError, "unknown"):
            self.build()

    def test_missing_java_and_rust_are_visible_not_success(self):
        self.row.update(java_evidence="src/absent", rust_crate="unassigned", dependencies="unknown")
        feature = self.build()["features"][0]
        self.assertIsNotNone(feature["referenceGap"])
        self.assertEqual(feature["unresolvedDependencies"], ["unknown"])
        self.assertEqual(feature["status"], "unanalyzed")

    def test_native_crate_ownership_gaps_are_executable_backlog(self):
        (self.root / "crates/tastegeo-new").mkdir()
        (self.root / "crates/tastegeo-new/Cargo.toml").write_text('[package]\nname="tastegeo-new"\n')
        report = self.build()
        self.assertTrue(any(d["kind"] == "native-ownership" for d in report["newDiscoveries"]))
        self.assertTrue(any(b["kind"] == "native-ownership" for b in report["backlog"]))

    def test_source_version_mismatch_is_rejected_without_checkout(self):
        contents = b'<project><version>3.1.0-SNAPSHOT</version></project>'
        blob = "b" * 40
        responses = [("a" * 40 + "\n").encode(), f"100644 blob {blob}\tsrc/pom.xml\0".encode(), f"{blob} blob {len(contents)}\n".encode() + contents + b"\n"]
        with patch.object(roadmap, "git", side_effect=responses):
            with self.assertRaisesRegex(ValueError, "version mismatch"):
                roadmap.reference_snapshot(self.root, self.scope)

    def test_mapping_candidates_keep_arrays_nested_calls_and_empty_annotations(self):
        text = '@RequestMapping(value={"/a", "/b(x)"}, method=RequestMethod.GET)\n@GetMapping\n@PostMapping(value=f("(x)"))'
        found = list(roadmap.java_mappings(text))
        self.assertEqual(len(found), 3)
        self.assertIn('"/b(x)"', found[0][1])
        self.assertEqual(found[1], ("GetMapping", "", 2))
        self.assertEqual(found[2][1], 'value=f("(x)")')
        with self.assertRaisesRegex(ValueError, "Unbalanced"):
            list(roadmap.java_mappings('@GetMapping(value=("x")'))

    def test_mutually_dependent_foundations_are_explicit(self):
        self.row["dependencies"] = "catalog"
        self.scope["foundationGroups"]["catalog"] = ["CAT-001"]
        other = {**self.row, "feature_id": "CAT-001", "dependencies": "security"}
        self.assertEqual(self.build([self.row, other])["mutualDependencyGroups"], [["CAT-001", "SEC-001"]])

    def test_receipt_requires_all_gates_and_current_input_output_hashes(self):
        source = self.root / "input.txt"
        output = self.root / "gate.log"
        source.write_text("candidate")
        output.write_text("PASS")
        finding = {"id": "A-FIX", "receipt": "receipt.json"}
        record = {"findingId": "A-FIX", "reference": self.scope["reference"], "inputs": {"input.txt": hashlib.sha256(source.read_bytes()).hexdigest()},
                  "outputs": {"gate.log": hashlib.sha256(output.read_bytes()).hexdigest()},
                  "gates": [{"name": name, "exit": 0} for name in ["live-http", "admin-tests", "admin-lint", "admin-production-build"]]}
        receipt = self.root / "receipt.json"
        receipt.write_text(json.dumps(record))
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "dev_verified_bound")
        source.write_text("changed candidate")
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "invalidated")
        record["gates"][0]["name"] = "unrelated-green-gate"
        receipt.write_text(json.dumps(record))
        self.assertIn("missing", roadmap.verify_receipt(self.root, finding, self.scope["reference"])["reason"])

    def backend_receipt(self):
        (self.root / "input").write_text("candidate")
        (self.root / "output").write_text("PASS")
        finding = {"id": "A-STORE", "receipt": "receipt.json", "verificationProfile": "server-only",
                   "verificationRationale": "Owned backend HTTP contract only; Admin is not qualified.",
                   "paths": ["crates/tastegeo-store-postgis/src/lib.rs"],
                   "requiredGates": ["postgis-debug", "postgis-release", "native-release-build"]}
        record = {"findingId": finding["id"], "verificationProfile": "server-only", "reference": self.scope["reference"],
                  "inputs": {"input": hashlib.sha256(b"candidate").hexdigest()},
                  "outputs": {"output": hashlib.sha256(b"PASS").hexdigest()},
                  "gates": [{"name": name, "exit": 0} for name in ["live-http", *finding["requiredGates"]]]}
        (self.root / "receipt.json").write_text(json.dumps(record))
        return finding, record

    def test_explicit_server_only_contract_does_not_invent_admin_success(self):
        finding, record = self.backend_receipt()
        self.assertFalse(any(g["name"].startswith("admin-") for g in record["gates"]))
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "dev_verified_bound")
        record["gates"].pop()
        (self.root / "receipt.json").write_text(json.dumps(record))
        self.assertIn("missing", roadmap.verify_receipt(self.root, finding, self.scope["reference"])["reason"])

    def test_server_only_profile_cannot_cover_applications_or_omit_scope(self):
        finding, _ = self.backend_receipt()
        for change in [{"paths": ["apps/admin/lib/client.ts"]}, {"paths": ["APPS\\admin\\lib.ts"]},
                       {"paths": ["../apps/admin"]}, {"paths": ["C:/apps/admin"]},
                       {"paths": []}, {"requiredGates": []}, {"verificationRationale": " "}]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                roadmap.verify_receipt(self.root, {**finding, **change}, self.scope["reference"])

    def test_verification_profiles_must_match_and_unknown_profiles_fail_closed(self):
        finding, record = self.backend_receipt()
        record.pop("verificationProfile")
        (self.root / "receipt.json").write_text(json.dumps(record))
        self.assertIn("profile mismatch", roadmap.verify_receipt(self.root, finding, self.scope["reference"])["reason"])
        with self.assertRaisesRegex(ValueError, "Unknown"):
            roadmap.verify_receipt(self.root, {**finding, "verificationProfile": "skip-all"}, self.scope["reference"])

    def test_changed_inputs_invalidate_before_reading_expensive_outputs(self):
        finding, _ = self.backend_receipt()
        (self.root / "input").write_text("changed")
        original = Path.read_bytes
        def guarded(path):
            if path == self.root / "output":
                raise AssertionError("invalid candidate must not revalidate old outputs")
            return original(path)
        with patch.object(Path, "read_bytes", guarded):
            result = roadmap.verify_receipt(self.root, finding, self.scope["reference"])
        self.assertEqual(result["status"], "invalidated")
        self.assertEqual(result["changed"], ["input"])
        self.assertIn("outputsNotChecked", result)

    def test_server_only_contract_still_checks_current_output_hashes(self):
        finding, _ = self.backend_receipt()
        (self.root / "output").write_text("changed result")
        result = roadmap.verify_receipt(self.root, finding, self.scope["reference"])
        self.assertEqual(result["status"], "invalidated")
        self.assertEqual(result["changed"], ["output"])

    def test_receipt_rejects_wrong_or_missing_reference_even_when_hashes_and_gates_match(self):
        self.scope["reference"] = {"version": "3.1.0-SNAPSHOT", "commit": "c" * 40}
        self.snapshot.update(self.scope["reference"])
        (self.root / "input").write_text("candidate")
        (self.root / "output").write_text("PASS")
        finding = {"id": "A-FIX", "stage": "A", "risk": 1, "features": ["SEC-001"],
                   "dependsOn": [], "summary": "scope", "acceptance": [], "receipt": "receipt.json"}
        self.scope["findings"] = [finding]
        record = {"findingId": "A-FIX", "reference": self.scope["reference"], "inputs": {"input": hashlib.sha256(b"candidate").hexdigest()},
                  "outputs": {"output": hashlib.sha256(b"PASS").hexdigest()},
                  "gates": [{"name": name, "exit": 0} for name in
                            ["live-http", "admin-tests", "admin-lint", "admin-production-build"]]}
        for reference in [None, {}, {"version": "2.27.1", "commit": "c" * 40},
                          {"version": "3.1.0-SNAPSHOT", "commit": "a" * 40}]:
            with self.subTest(reference=reference):
                (self.root / "receipt.json").write_text(json.dumps({**record, "reference": reference}))
                result = self.build()["implementationUnits"]["A-FIX"]
                self.assertEqual(result["status"], "invalidated")
                self.assertIn("Reference", result["reason"])
        (self.root / "receipt.json").write_text(json.dumps({**record, "reference": self.scope["reference"]}))
        self.assertEqual(self.build()["implementationUnits"]["A-FIX"]["status"], "dev_verified_bound")

    def test_receipt_reference_binding_must_exist_and_keep_its_hash(self):
        (self.root / "input").write_text("candidate")
        (self.root / "output").write_text("PASS")
        proof = self.root / "reference.json"
        proof.write_text("pinned reference")
        reference = {**self.scope["reference"], "binding": proof.name,
                     "bindingSha256": hashlib.sha256(proof.read_bytes()).hexdigest()}
        record = {"findingId": "A-FIX", "reference": reference,
                  "inputs": {"input": hashlib.sha256(b"candidate").hexdigest()},
                  "outputs": {"output": hashlib.sha256(b"PASS").hexdigest()},
                  "gates": [{"name": name, "exit": 0} for name in
                            ["live-http", "admin-tests", "admin-lint", "admin-production-build"]]}
        path = self.root / "receipt.json"
        path.write_text(json.dumps(record))
        finding = {"id": "A-FIX", "receipt": path.name}
        check = lambda: roadmap.verify_receipt(self.root, finding, self.scope["reference"])
        self.assertEqual(check()["status"], "dev_verified_bound")
        self.assertEqual(check()["receipt"], path.name)
        proof.write_text("changed reference")
        self.assertIn("Reference binding hash", check()["reason"])
        proof.unlink()
        self.assertEqual(check()["status"], "invalidated")
        reference.pop("bindingSha256")
        path.write_text(json.dumps(record))
        self.assertIn("incomplete", check()["reason"])
        reference.update(binding="../outside.json", bindingSha256="a" * 64)
        path.write_text(json.dumps(record))
        with self.assertRaisesRegex(ValueError, "escapes"):
            check()

    def test_old_evidence_is_only_reviewed_and_changed_inputs_are_named(self):
        source = self.root / "source.txt"
        source.write_text("before")
        (self.root / "old.json").write_text(json.dumps({"source": {"source.txt": hashlib.sha256(source.read_bytes()).hexdigest()}}))
        source.write_text("after")
        evidence = roadmap.evidence_bindings(self.root, [{"path": "old.json", "features": ["SEC-001"]}])[0]
        self.assertEqual(evidence["changed"], ["source.txt"])
        self.assertEqual(evidence["status"], "input-review-only")

    def test_native_finding_cannot_be_qualified_by_admin_gates_alone(self):
        (self.root / "input").write_text("candidate")
        (self.root / "output").write_text("result")
        record = {"findingId": "A-NATIVE", "reference": self.scope["reference"], "inputs": {"input": hashlib.sha256(b"candidate").hexdigest()},
                  "outputs": {"output": hashlib.sha256(b"result").hexdigest()},
                  "gates": [{"name": name, "exit": 0} for name in ["live-http", "admin-tests", "admin-lint", "admin-production-build"]]}
        path = self.root / "native-receipt.json"
        path.write_text(json.dumps(record))
        finding = {"id": "A-NATIVE", "receipt": "native-receipt.json", "requiredGates": ["native-release-tests"]}
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "invalidated")
        record["gates"].append({"name": "native-release-tests", "exit": 1})
        path.write_text(json.dumps(record))
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "invalidated")
        record["gates"][-1]["exit"] = 0
        path.write_text(json.dumps(record))
        self.assertEqual(roadmap.verify_receipt(self.root, finding, self.scope["reference"])["status"], "dev_verified_bound")
        finding["requiredGates"] = "native-release-tests"
        with self.assertRaisesRegex(ValueError, "Invalid required"):
            roadmap.verify_receipt(self.root, finding, self.scope["reference"])

    def test_evidence_cannot_read_outside_project(self):
        with self.assertRaisesRegex(ValueError, "escapes"):
            roadmap.evidence_bindings(self.root, [{"path": "../outside.json"}])

    def test_bounded_assessment_preserves_open_gaps_and_stage_acceptance(self):
        document = self.root / "review.json"
        document.write_text(json.dumps({"reference": self.scope["reference"]}))
        self.scope["findings"] = [
            {"id": fid, "stage": "A", "risk": 1, "features": ["SEC-001"],
             "dependsOn": [], "summary": "scope", "acceptance": []} for fid in ["A-FIX", "A-GAP"]]
        self.scope["assessments"] = [{"id": "ASSESS-SEC-001", "path": "review.json",
            "sha256": hashlib.sha256(document.read_bytes()).hexdigest(),
            "findingIds": ["A-FIX"], "remainingFindings": ["A-GAP"]}]
        def receipt(_root, finding, _reference):
            return {"status": "dev_verified_bound" if finding["id"] == "A-FIX" else "pending"}
        with patch.object(roadmap, "verify_receipt", side_effect=receipt):
            report = self.build()
            tasks = {t["id"]: t for t in report["backlog"]}
            self.assertEqual(tasks["ASSESS-SEC-001"]["status"], "reviewed_partial_bound")
            self.assertEqual(tasks["ASSESS-SEC-001"]["dependsOn"], ["A-FIX"])
            self.assertEqual(tasks["A-GAP"]["status"], "pending")
            self.assertEqual(tasks["STAGE-A"]["status"], "pending")
            self.assertTrue(tasks["A-GAP"]["executable"])
            self.assertFalse(tasks["STAGE-A"]["executable"])
            self.assertIn("A-GAP", tasks["STAGE-A"]["blockedBy"])
            self.assertEqual(report["features"][0]["status"], "partial")
            self.assertFalse(report["overallComplete"])
            document.write_text("changed review")
            self.assertEqual(next(t for t in self.build()["backlog"] if t["id"] == "ASSESS-SEC-001")["status"], "invalidated")
            document.write_text(json.dumps({"reference": self.scope["reference"]}))
        with patch.object(roadmap, "verify_receipt", return_value={"status": "invalidated"}):
            self.assertEqual(next(t for t in self.build()["backlog"] if t["id"] == "ASSESS-SEC-001")["status"], "invalidated")

    def test_assessment_rejects_unknown_findings(self):
        self.scope["assessments"] = [{"id": "ASSESS-SEC-001", "findingIds": ["missing"], "remainingFindings": []}]
        with self.assertRaisesRegex(ValueError, "unresolved"):
            self.build()

    def test_reference_version_or_commit_change_does_not_promote_old_local_success(self):
        for evidence, current in [
            ({"version": "2.27.1", "commit": "a" * 40}, {"version": "3.1.0-SNAPSHOT", "commit": "c" * 40}),
            ({"version": "2.27.1", "commit": "a" * 40}, {"version": "2.27.1", "commit": "c" * 40}),
            ({"version": "3.1.0-SNAPSHOT", "commit": "a" * 40}, {"version": "3.1.0-SNAPSHOT", "commit": "c" * 40}),
        ]:
            document = self.root / "reference-review.json"
            document.write_text(json.dumps({"reference": evidence}))
            self.scope["reference"] = current
            self.snapshot.update(current)
            self.scope["findings"] = [{"id": "A-FIX", "stage": "A", "risk": 1, "features": ["SEC-001"], "dependsOn": [], "summary": "scope", "acceptance": []}]
            self.scope["assessments"] = [{"id": "ASSESS-SEC-001", "path": document.name, "sha256": hashlib.sha256(document.read_bytes()).hexdigest(), "findingIds": ["A-FIX"], "remainingFindings": []}]
            with patch.object(roadmap, "verify_receipt", return_value={"status": "dev_verified_bound"}):
                report = self.build()
            task = next(t for t in report["backlog"] if t["id"] == "ASSESS-SEC-001")
            self.assertEqual(task["status"], "reference_revalidation_required")
            self.assertEqual(report["implementationUnits"]["A-FIX"]["status"], "dev_verified_bound")
            self.assertEqual(report["features"][0]["referenceVerification"], "revalidation_required")
            self.assertFalse(report["overallComplete"])

    def test_reference_prerequisite_blocks_old_assessment_and_unreviewed_work(self):
        self.scope["findings"] = [{"id": "A-REFERENCE", "stage": "A", "risk": 0, "features": ["SEC-001"], "dependsOn": [], "summary": "reference runtime", "acceptance": []}]
        self.scope["referencePrerequisite"] = "A-REFERENCE"
        report = self.build()
        tasks = {t["id"]:t for t in report["backlog"]}
        self.assertTrue(tasks["A-REFERENCE"]["executable"])
        self.assertIn("A-REFERENCE", tasks["ASSESS-SEC-001"]["blockedBy"])
        self.scope["referencePrerequisite"] = "MISSING"
        with self.assertRaisesRegex(ValueError, "Unknown reference prerequisite"):
            self.build()

    def historical_finding(self):
        finding, record = self.backend_receipt()
        finding.update(stage="A", risk=1, features=["SEC-001"], dependsOn=[],
                       summary="scope", acceptance=[], status="implemented-scoped")
        record.update(baseline="b" * 40, scope="backend contract only")
        (self.root / finding["receipt"]).write_text(json.dumps(record))
        self.scope["findings"] = [finding]
        return finding, record

    def test_candidate_invalidation_preserves_implementation_and_scoped_history(self):
        finding, _ = self.historical_finding()
        (self.root / "input").write_text("new candidate")
        report = self.build()
        state = report["implementationRecords"][finding["id"]]
        self.assertEqual(state["declaredStatus"], "implemented-scoped")
        self.assertEqual(state["currentVerification"], "invalidated")
        self.assertEqual(state["retainedQualification"]["status"], "retained_scoped_pass_record")
        task = next(t for t in report["backlog"] if t["id"] == finding["id"])
        self.assertEqual(task["workType"], "candidate-revalidation")
        self.assertFalse(report["overallComplete"])
        self.assertEqual(report["progressAccounting"]["retainedScopedPassRecords"], 1)

    def test_other_reference_record_survives_without_becoming_current_pass(self):
        finding, record = self.historical_finding()
        record["reference"] = {"version": "older", "commit": "d" * 40}
        (self.root / finding["receipt"]).write_text(json.dumps(record))
        report = self.build()
        state = report["implementationRecords"][finding["id"]]
        self.assertFalse(state["retainedQualification"]["referenceMatchesActive"])
        self.assertEqual(state["currentVerification"], "invalidated")
        self.assertEqual(report["features"][0]["currentVerification"], "not_attested")

    def test_decomposition_labels_do_not_report_historical_work_as_missing(self):
        report = self.build()
        text = roadmap.render(report)
        self.assertIn("범위 미분해", text)
        self.assertIn("미구현 판정이 아닙니다", text)
        self.assertIn("기존 조사: verified", text)
        self.assertFalse(report["overallComplete"])
        self.assertEqual(report["progressAccounting"]["workTypes"]["integration-acceptance"], 6)

    def test_preserved_assessment_is_separate_from_current_prerequisite_pass(self):
        finding, _ = self.historical_finding()
        document = self.root / "review.json"
        document.write_text(json.dumps({"reference": self.scope["reference"]}))
        self.scope["assessments"] = [{"id": "ASSESS-SEC-001", "path": document.name,
            "sha256": hashlib.sha256(document.read_bytes()).hexdigest(),
            "findingIds": [finding["id"]], "remainingFindings": []}]
        (self.root / "input").write_text("new candidate")
        report = self.build()
        review = next(t for t in report["backlog"] if t["id"] == "ASSESS-SEC-001")
        self.assertEqual(review["status"], "invalidated")
        self.assertEqual(review["workType"], "candidate-revalidation")
        self.assertFalse(report["overallComplete"])

    def test_residual_audit_separates_existing_code_from_unqualified_profiles(self):
        finding, _ = self.historical_finding()
        finding["status"] = "partial"
        finding["residualAudit"] = {"classification": "implemented-unqualified-profiles"}
        (self.root / "input").write_text("new candidate")
        report = self.build()
        task = next(t for t in report["backlog"] if t["id"] == finding["id"])
        self.assertEqual(task["workType"], "verification-pending")
        self.assertFalse(report["overallComplete"])

    def test_confirmed_residual_gap_survives_a_retained_partial_pass(self):
        finding, _ = self.historical_finding()
        finding["residualAudit"] = {"classification": "confirmed-unimplemented"}
        (self.root / "input").write_text("new candidate")
        report = self.build()
        task = next(t for t in report["backlog"] if t["id"] == finding["id"])
        self.assertEqual(task["workType"], "implementation-gap")
        self.assertIsNotNone(report["implementationRecords"][finding["id"]]["retainedQualification"])

    def test_stage_cycles_fail_and_all_backlog_dependencies_resolve(self):
        report = self.build()
        ids = {task["id"] for task in report["backlog"]}
        self.assertTrue(all(set(task["dependsOn"]) <= ids for task in report["backlog"]))
        self.scope["stages"][0]["dependsOn"] = ["B"]
        self.scope["stages"][1]["dependsOn"] = ["A"]
        with self.assertRaisesRegex(ValueError, "cycle"):
            self.build()


if __name__ == "__main__":
    unittest.main()

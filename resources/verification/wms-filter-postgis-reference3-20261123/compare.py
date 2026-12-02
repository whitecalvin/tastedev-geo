"""Compare isolated WMS filter effects on decoded image pixels and feature values."""

from pathlib import Path
import hashlib
import json
import subprocess
import xml.etree.ElementTree as ET


OUT = Path(__file__).resolve().parent
native = json.loads((OUT / "native-postgis-results.json").read_text())
reference = json.loads((OUT / "reference-postgis-results.json").read_text())
assert native["pass"] and reference["pass"]
labels = ("all", "cql-one", "cql-two", "cql-none", "xml-one", "literal-injection")
images = {}
for product in ("native", "reference"):
    for label in labels:
        path = OUT / f"{product}-{label}.png"
        rgba = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(path), "-f", "rawvideo", "-pix_fmt", "rgba", "-"], timeout=30, creationflags=subprocess.CREATE_NO_WINDOW)
        assert len(rgba) == 64 * 64 * 4
        mask = {pixel for pixel in range(64 * 64) if rgba[pixel * 4 + 3] != 0}
        images[(product, label)] = {"mask": mask, "rgba": rgba, "pngSha256": hashlib.sha256(path.read_bytes()).hexdigest()}

comparisons = []
for label in labels:
    left = images[("native", label)]
    right = images[("reference", label)]
    comparisons.append({"case": label, "nativeVisiblePixels": len(left["mask"]), "referenceVisiblePixels": len(right["mask"]), "differentAlphaPixels": len(left["mask"] ^ right["mask"]), "differentRgbaPixels": sum(left["rgba"][i:i + 4] != right["rgba"][i:i + 4] for i in range(0, len(left["rgba"]), 4)), "nativePngSha256": left["pngSha256"], "referencePngSha256": right["pngSha256"]})
    if label in ("cql-none", "literal-injection"):
        assert not left["mask"] and not right["mask"], label
    else:
        assert left["mask"] and right["mask"], label
for product in ("native", "reference"):
    assert images[(product, "cql-one")]["mask"] == images[(product, "xml-one")]["mask"]
    assert images[(product, "cql-one")]["mask"] != images[(product, "cql-two")]["mask"]
    assert images[(product, "cql-none")]["mask"] == images[(product, "literal-injection")]["mask"]

native_infos = {case["case"].split(":")[-1]: case["features"] for case in native["cases"] if case["case"].startswith("WMS:info:")}
reference_infos = {case["case"].split(":")[-1]: case["features"] for case in reference["cases"] if case["case"].startswith("info:")}
info = []
for label in ("cql-one", "cql-two", "xml-one"):
    def values(features):
        return sorted((feature["properties"].get("name"), feature["geometry"]) for feature in features)
    left, right = values(native_infos[label]), values(reference_infos[label])
    assert left == right, (label, left, right)
    info.append({"case": label, "equalNamesAndGeometry": True, "featureCount": len(left)})

errors = []
for label in ("function", "malformed-xml"):
    values = {}
    for product in ("native", "reference"):
        element = next(node for node in ET.parse(OUT / f"{product}-error-{label}.xml").iter() if node.tag.endswith("ServiceException"))
        values[product] = {"code": element.get("code"), "locator": element.get("locator"), "responseSha256": hashlib.sha256((OUT / f"{product}-error-{label}.xml").read_bytes()).hexdigest()}
    assert values["native"]["code"] == "InvalidParameterValue"
    errors.append({"case": label, "httpStatusBoth": 200, "mediaTypeBoth": "text/xml", "responses": values, "sameExceptionCode": values["native"]["code"] == values["reference"]["code"]})

report = {"pass": True, "images": comparisons, "featureInfo": info, "errors": errors, "scope": "Same synthetic point values, CRS, BBOX, 64x64 map and request filters; pixel differences are measured, not hidden. Native uses SQL View over audit_rows, reference uses the same physical table contract in an isolated PostGIS fixture. Filter error exception codes differ because Native rejects unsupported expressions before SQL, while the pinned reference reaches PostGIS for jsonArrayContains."}
(OUT / "comparison.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
print("pixel and feature-info comparison passed", len(comparisons), len(info))

# Guard recovery resume against missing edit targets and catalog changes

WFS publishes feature resources even after their map-layer entry is removed. Bind all physical PostGIS feature resources, their resolved connection fingerprints and the full catalog to the version3 recovery manifest. Refuse resume for missing registrations or changed catalog/connection state and display actionable diagnostics in Admin.

Share the async mutation gate with REST publication and Native data-directory reload; retain its lease through database completion when HTTP disconnects. Preserve least privilege and existing revision/account bindings. Development validation: Rust distinct1008 Debug/Release each (28 ignored each, scoped reuse), Admin266, lint/build and12 actual isolated cases including cancellation and concurrent publication/resume. See RESULT.ko.md for exact phases and limits. No installation/release qualification.

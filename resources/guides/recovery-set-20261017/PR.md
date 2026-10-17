# Bind recovery resume to an externally trusted backup set

Operators can restore the wrong combination of backup, catalog and manifest. Add a byte-pinned recovery set binding actual backup SHA/version3 manifest/catalog/targets, durable restore confirmation and fail-closed transitions. Add the Admin step flow/local file hash and a read-only streaming set tool. Require an explicit operator schema migration; do not widen runtime privileges.

Validation: Rust distinct1010 Debug/Release each (28 ignored); Admin268; full lint/build;12 real isolated logical restore/restart/lost-response/concurrent-resume cases. See RESULT.ko.md for scope, retries and unchanged evidence. No installer/release/production qualification.

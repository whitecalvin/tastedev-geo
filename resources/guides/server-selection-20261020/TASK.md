# Server selection consistency

Baseline: 72b0a39; initial tree clean. Scope: Admin selection queue, rollback, tree/search/tab selection and production browser verification. No Rust/DB/installer/release changes.

Gates: Admin full native Node tests (no separate Debug/Release modes), ESLint, isolated production build/type checks and production browser scenarios. Prior verification retained; changed Admin compilation inputs invalidate earlier Admin build.

Completed: DEV_VERIFIED_SERVER_SELECTION_CONSISTENCY. See checkpoint.json, RESULT.ko.md and final-readback.json. All failed gates and raw logs are preserved; tracked guide log copies normalize trailing whitespace/CRLF and retain raw SHA in their metadata.

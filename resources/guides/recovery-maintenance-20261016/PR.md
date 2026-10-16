# Make recovery maintenance and blocked draft review explicit

Feature writes now stop behind a durable PostGIS maintenance fence, with revision-based operator transitions and atomic state/audit commits. Admin requires an account/connection/layer-bound status token, guides generation rotation and verify/resume, and compares blocked drafts against current features before preparing an explicit fresh request. The old intent remains preserved and later concurrent edits still conflict.

Validation: Rust Debug/Release distinct1001 each with28 ignored; workspace Clippy/fmt and Native optimized build. Admin263 distinct, lint/final production build. Owned Server/Admin/PostGIS and two browsers: business12 plus UI2 cases, with prior/final Admin artifacts and exact reuse scopes retained. No installer, publication or operational-data changes. External generation changes and writer shutdown remain required operator steps; this does not certify arbitrary backup integrity.

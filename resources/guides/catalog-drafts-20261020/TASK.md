# Catalogue draft recovery

Baseline3197f3f, clean initial tree. Reuse account draft owner, sanitize private fields, restore only same account, compare current state and atomically reject stale writes under Native catalogue gate. Catalogue-wide incarnation/generation token is conservative. Real isolated Server/Admin routes required. Existing operations/installers untouched.

Gates: affected Native Debug/Release tests, server Clippy/fmt/Release build, Admin tests/lint/production build; real dual-browser/auth/expiry/concurrency/restart exercises. Reuse unchanged gates and resume failed gates only.

Completed: account-bound common catalogue drafts; real isolated Native/Admin23 unique cases; Rust Debug/Release1014 each (28 ignored), Admin285, lint/fmt/production builds. See RESULT.ko.md and checkpoint.json. No commit, package, installation or deployment.

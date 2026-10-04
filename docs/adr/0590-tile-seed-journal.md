# ADR 0590: Tile seed tasks survive a restart

## Context

Seed tasks lived only in memory (ADR 0588 and the seed queue). A service restart, an update or a
crash dropped every waiting and running task without a trace, so the operator had to notice and
submit them again.

## Decision

When the server has a tile cache directory, it keeps a journal, `seed-queue.json`, in that
directory (`AppState::with_seed_journal`, `SEED_JOURNAL_FILE`). The tile cache only evicts and
removes `.tile` files, so the journal is not at risk from it.

The journal is a JSON array with one entry per waiting or running task:

- the layer;
- the original `seedRequest`;
- the requesting operator's subject and roles.

The `type` of a `reseed` is stored as `seed`, because the layer was already cleared when the
request was accepted. The journal is rewritten under a lock, through a temporary file and an atomic
rename, when a task is queued and when it ends (done, failed or stopped). Finished tasks therefore
leave it.

At startup, `resume_seeds` reads the journal and plans every entry again with the same validation
as the REST handler (`plan_seed`), against the current catalog. Entries whose layer is gone or whose
request no longer plans are skipped. The server log records how many tasks were resumed and how
many were skipped. Each running task also records its position. When it starts a new row, all
earlier tiles have finished, so the task stores the next (level, row) and its done count. The
journal is rewritten with this position at most every 5 seconds (`SEED_CHECKPOINT`), and also when
the task is queued or ends. A resumed task skips the rows before its saved position and continues
the progress count from the saved number. Rows after the checkpoint that were already walked come
back from the cache.

## Consequences

Operators no longer lose queued seeding to a restart. A resumed task renders as the operator who
requested it, with the roles they had at that time. A role removed while the server was down
still applies to that task until it ends; stopping the task (`kill_all`) removes it from the
journal. Waiting for the in-flight tiles at each row boundary costs a little
parallelism on short rows.

# ADR 0434: Immutable evidence ancestor chain

- Status: accepted
- Date: 2026-08-22

## Context

The shared release-evidence intake rejected a symlink leaf and bound an open file handle to the
current path identity, but it still followed a symlink or junction in any parent directory. That
allowed an evidence or output path to be redirected through an unreviewed directory alias while
all leaf-file checks passed.

## Decision

Resolve each evidence path to a lexical absolute path without canonicalizing links. Require every
existing ancestor above the leaf to be a directory and not a symlink. Perform this check before and
after each shared bounded read or digest and before every shared verified create-new write. Register
reader/digest ancestor rejection as `SUPPLY-036` and writer ancestor rejection as `SUPPLY-037`.

## Consequences

All release gates using the shared evidence helpers now fail closed on symlinked and junction parent
directories in addition to leaf links, byte mutation, size drift, and file-identity substitution.
Operators must use a direct link-free path for release evidence. This does not synthesize a PASS
decision, signature, production observation, or final acceptance evidence.

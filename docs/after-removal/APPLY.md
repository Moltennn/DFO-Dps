# Apply at deletion

Every file in this directory is the post-deletion version of a document. Nothing
here is live yet: the JavaScript is still in the tree at stage E, so these files
sit beside the originals and are copied over at the deletion commit.

Read [`DELETE.md`](DELETE.md) first. Do the moves below in the order given, then
delete the list, then run `cd rust && cargo xtask gate`.

## Edited in place (true both before and after the deletion)

These were changed in the repository directly, because the statement is correct
with the JavaScript present and with it gone:

- `docs/LOADOUT-BENCHMARK.md`, `docs/benchmark/RESULTS.md` — marked historical;
  the benchmark is dropped and not ported.
- `docs/benchmark/HISTORICAL.md` — new note saying the directory is history, not a live claim.
- `README.md` — the development section already used `cargo xtask` (stage D).
- `NOTICE` — unchanged; it still carries both upstream MIT texts. Its two
  stale clauses (`tools/rust-data.mjs`, and this project's own `src/*.js`) are
  item 5 in "Moves that are source edits", because both files still exist today.
- `THIRD-PARTY-NOTICES` (new), with
  `rust/dfo-cli/tests/third_party_notices.rs`.
- `docs/after-removal/pre-push.sample` — the new hook, **not installed**.

## Copy over an existing file

| From here | Over | Why the original cannot stay |
|---|---|---|
| `README.md` | `README.md` | Drops the "JavaScript CLI is the test reference", the `package.json` `bin` paragraph, the `npm`/`node tools/` development commands and the `test/*.js` citations; keeps every mechanism, citation and ASSUMPTION label, with `@a3eb1605` paths said to be the `last-js` tag. |
| `docs/USAGE.md` | `docs/USAGE.md` | Removes the JS test-reference intro; rewrites sections 11-12 (which were `import … from './src/…'` library examples) as what the CLI does; drops the Node line from troubleshooting. |
| `METHOD.md` | `METHOD.md` | Adds the note that `src/`/`vendor/` paths are `@a3eb1605` citations; replaces `simulateFight`/`simulateRelayFight` names; drops the benchmark's `cardDps`. |
| `rust/README.md` | `rust/README.md` | The intro says the JS reference has been removed; the verification-status note; the `Run`, `Vectors` and per-stage `Run (R3a/R3b/R4a)` blocks use `cargo xtask` instead of `node tools/*.mjs`; the frozen-oracle and CLI-snapshot sections describe `--from rust` as the only recorder. |
| `rust/FORGE-API.md` | `rust/FORGE-API.md` | The vendor paths become `@a3eb1605`/`last-js` citations; the parity sections say "wrote … replays the committed sample". |
| `docs/SOURCES.md` | `docs/SOURCES.md` | The pin table, the vendored-subset table and the source-mapping table now name the Rust module on the left and the `@a3eb1605` path on the right; "Where that source lives now" says the tree is gone and names the `last-js` tag. The two upstream-license rows point at `NOTICE`. |

## Add a file

| From here | To | Note |
|---|---|---|
| `pre-push.sample` | *(offered for review; the user installs it)* | `.git/hooks/pre-push`, `chmod +x`. It gates the worktree being pushed (`git rev-parse --show-toplevel`), refuses a dirty tree or a pushed commit that is not HEAD, and runs `cargo xtask gate` with no tier knob but one loud `DFO_SKIP_PREPUSH=1` bypass. It is **not** installed by this stage. |

The installed hook today is in the **primary checkout**, not this worktree
(`.git` here is a file pointing at the primary checkout's `.git/worktrees/<name>`;
`git rev-parse --git-common-dir` prints the hooks' home).
It runs `npm test` and `npm run -s vendor:verify`; both go with the JavaScript,
so it must be replaced at deletion or every push fails. `git rev-parse
--git-path hooks/pre-push` prints the path to change.

## Moves that are source edits, not document copies

These cannot be done by copying a file; they belong to the deletion commit:

1. **`tools/gate-timings.json` → `rust/gate-timings.json`.** Update the two
   `repo_root().join("tools/gate-timings.json")` sites in
   `rust/xtask/src/gate.rs` (`:249`, `:260`). Until then the gate reads the file
   from `tools/`, which is deleted in the same commit.
2. **`rust/dfo-cli/tests/oracle_key.rs` is deleted**, not moved (DELETE.md §6).
   It is the only test that copies `bin/`, `src/`, `vendor/` and
   `package.json`.
3. **`rust/dfo-cli/tests/common/oracle.rs`'s live tier.** Under the default
   replay it spawns nothing, but `code_fingerprint()` still hashes the deleted
   JavaScript tree and `js_batch()` still builds `Command::new("node")`.
   Deleting `oracle_key.rs` removes that file's users; the remaining live-tier
   code is dead but fails loudly if selected. Decide in the deletion commit:
   keep it as the documented live tier (smallest diff) or remove it (a bigger
   Rust edit). `DELETE.md` §7 item 2 records both.
4. **`rust/dfo-core/tests/*_oracle.mjs`** are deleted while the Rust tests still
   pass their paths as strings to `oracle_lines(name, script)`. The string is
   only used to name the answer and to run the live script, so keeping the call
   is correct; dropping the parameter is optional and larger.
5. **`NOTICE`'s two stale clauses.** Neither may be dropped; both are rewritten in the deletion commit:
   a. the generator clause "derived from it by `tools/rust-data.mjs`" becomes "derived from it by the generator that
      was removed with the JavaScript; the committed files under `rust/dfo-core/src/generated` are the record";
   b. the derivation clause naming **this project's own `src/*.js` modules** ("the values read from this project's own
      src/*.js modules, some of which restate Daggerfall Unity's formulas (attributed above)") must keep the
      Daggerfall Unity attribution and say the values were read from those modules **while they existed** (`last-js`).
      That sentence is the only place recording that part of the generated tables restates DFU formulas, so deleting
      `src/` never justifies deleting it.
   The generated-file headers themselves still say `tools/rust-data.mjs`; they are pinned by the data lock, so leave
   them and let the README explain (`rust/dfo-core/src/generated/MANIFEST` records the provenance line).

## Checks after applying

```bash
# the documents no longer promise a Node command
grep -rn 'node tools/\|npm run\|node bin/dfo-dps.js\|DFO_ORACLE=live' README.md METHOD.md docs/*.md rust/README.md rust/FORGE-API.md
# expect: only deliberate history/citation mentions (search and read each)

# every moved doc's citations keep their pinned form
grep -rn '@a3eb1605' README.md METHOD.md docs/*.md rust/README.md rust/FORGE-API.md
# expect: the same citations as before the move, no bare a3eb1605 line numbers invented

# NOTICE carries no un-openable path without a past-tense sentence around it
grep -n 'rust-data.mjs\|src/\*\.js' NOTICE

cd rust && cargo xtask gate
cargo test -p dfo-cli --test third_party_notices
```

The last two must pass with the JavaScript gone. If `cargo xtask gate` fails
because a test still reads `bin/`, `src/`, `vendor/` or `package.json`, the
failure names the file; that is the gate doing its job, and the fix is the
deletion list's, not a skipped test.

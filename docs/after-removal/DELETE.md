# What to delete when the JavaScript goes

Stage E prepares this list; **nothing here is deleted yet**. Every path is a
tracked file or directory at `866e8f4` (branch `rust-rewrite`). The count next
to a directory is its tracked file count from `git ls-files`.

Run the gate **before** deleting, so the red/green pair exists:

```bash
cd rust && cargo xtask gate
```

Then delete this list in one commit and run it again. A green gate after the
deletion is the proof the deletion was safe **only when section 7 is done too**:
the Rust suite never reads these paths at run time, but eight places *name*,
*hash* or *compare* them — the snapshot cache key (`tests/common/oracle.rs`),
the `--from js` refusal (`xtask/src/snapshots.rs`), the cli-hardening paths, the
gate's timings file, the dist-pin comparison (`xtask/src/dist.rs`), the dist
citation scan, an untracked hook, and the documents. Section 7 lists each with
what breaks if it is skipped; section 8 is the licence side.

## 1. JavaScript source, CLI and package files

| Path | Files | What it is |
|---|---:|---|
| `src/` | 37 | The JavaScript model, CLI and page writers (`save.js`, `cli.js`, `model.js`, …). |
| `bin/dfo-dps.js` | 1 | The JavaScript CLI entry point (`package.json`'s `bin`). |
| `package.json` | 1 | The npm package: `bin`, `scripts` (`test`, `benchmark`, `vendor:*`), `engines.node`. |

References that must be gone from the tree first (or that die with the path):

- `package.json` is read by `rust/dfo-cli/tests/common/oracle.rs:1432` and
  `rust/dfo-cli/tests/oracle_key.rs:78,144,152`: those read the JavaScript
  tree's `bin/`, `src/`, `vendor/` and `package.json`. Both files carry the
  JavaScript-oracle cache and go in section 7.
- `src/save.js`'s existence is a switch: `rust/xtask/src/lib.rs:271`
  (`js_present()`), used by `rust/xtask/src/snapshots.rs:722` to refuse
  `bless --from js`.
- `bin/dfo-dps.js` is named in **33** tracked files outside `src/`, `bin/`,
  `test/`, `tools/`, `vendor/`: `README.md`, `docs/USAGE.md`, `package.json`,
  `rust/README.md`, `rust/dfo-cli/src/main.rs` (comments only), and 28
  `rust/dfo-cli/tests/*.rs` differential headers. The test headers are comments
  and stay accurate only if the snapshot harness keeps answering the same calls;
  see APPLY.md's note.

## 2. The historical benchmark artifacts

| Path | Files | What it is |
|---|---:|---|
| `docs/charts/` | 11 | The benchmark's SVG charts (historical). |
| `docs/benchmark/` | 6 | `RESULTS.md`, `results.json` and four CSVs (historical: the benchmark is dropped, not ported). |

Do **not** delete `docs/LOADOUT-BENCHMARK.md` or `docs/benchmark/HISTORICAL.md`: they are the method's record and the
pointer that says the directory is history. If the directory goes, the note goes with it and
`docs/LOADOUT-BENCHMARK.md` is the only record left. Nothing under `rust/` reads any of these files.

## 3. The JavaScript test suite

| Path | Files | What it is |
|---|---:|---|
| `test/` | 110 | 93 `test/*.test.js` files, the `test/harness/*` oracle harness, and `test/fixtures/defaultFlip14512.json`. |

- 124 tracked files mention a `test/...js`/`.mjs` path; 79 of them are under `test/`
  itself. Outside it, the mentions are history and citations: `README.md`,
  `docs/SOURCES.md`, `docs/LOADOUT-BENCHMARK.md`, `CHANGELOG-MECHANICS.md`,
  `package.json`, `rust/PORTED-TESTS.md`, `rust/WAIVERS.md`, `rust/FORGE-API.md`,
  `rust/README.md`, `rust/BUILD-14631.md`, the 24 `rust/dfo-core/tests/ported_*`
  and `gear_14631` headers that say what each ported test replaced, and (inside
  the trees being deleted) `src/`, `tools/` and `vendor/`. Those are prose, not
  reads.
- `test/vendor-manifest.test.js` and `test/harness/*` are the only readers of
  `vendor/` (the section above) besides the Rust `dist` pin check.
- `test/benchmark.test.js` and `tools/benchmark-loadouts.mjs` go with the
  dropped benchmark (docs/LOADOUT-BENCHMARK.md now says it is historical).

## 4. Vendored upstream and data

| Path | Files | What it is |
|---|---:|---|
| `vendor/upstream/` | 476 | The pinned client subset at `a3eb1605` (`src/`, `MANIFEST.json`, `STUBS.md`, `LICENSE.upstream`, `LICENSE.upstream.md`, `vendor/`). |
| `vendor/firmament/` | 3 | `firmamentLaw.js`, `firmamentTree.js`, `README.md`. |
| `vendor/enchanting/` | 2 | `itemTemplates.json`, `README.md`. |
| `vendor/dist-pins/` | 1 | `0.1.14631.json`, the shipped-build pin record. |
| `vendor/` | 482 | The whole tree (all four rows above). |

**Move before deleting.** `vendor/dist-pins/0.1.14631.json` has a committed
copy at `rust/dist-pins/0.1.14631.json` already (`cargo xtask dist --check`
compares them while `vendor/` exists and skips the comparison when it is gone:
`rust/xtask/src/dist.rs:164-179`). No other `vendor/` file is read at run time:
the Rust core has its own generated tables and `rust/dfo-core/src/generated/*`
carries the `// source: vendor/...` provenance lines. `git ls-files rust/dist-pins`
shows the copy is tracked, so nothing needs to move for this one.

Attribution that must survive the deletion (see section 8): the upstream MIT
text, the Daggerfall Unity MIT text, and the `dist:` provenance in
`rust/BUILD-14631.md` and `CHANGELOG-MECHANICS.md`.

## 5. Tooling (all JavaScript)

| Path | Files | What it is |
|---|---:|---|
| `tools/` | 32 | The JS gate entry point (`gate.mjs`), the JS vector generators (`rust-*.mjs`), the vendor tools, the benchmark, the oracle/snapshot recorders, `gate-timings.json`. |

The installed pre-push hook is **not** a tracked file: it is
`<primary checkout>/.git/hooks/pre-push` (this worktree's `.git` is a file; `git rev-parse --git-common-dir` prints
the directory),
and it runs `npm test` + `npm run -s vendor:verify`. Replace or delete it at
deletion (section 7, item 7); it is untracked, so no `git ls-files` line covers
it.

Detail and what replaces each:

| File | Replacement |
|---|---|
| `tools/gate.mjs` | `cargo xtask gate` (already the real gate; `gate.mjs` only wraps it and runs the JS tier). |
| `tools/gate-timings.json` | **Keep**, but move to `rust/gate-timings.json` (see APPLY.md); `rust/xtask/src/gate.rs:249,260` reads it from `tools/`. |
| `tools/js-isolation-check.mjs` | Deleted. Its proof lives in the gate's PATH (only `sh` and `head`), and it must not outlive the JS. |
| `tools/oracle-freeze.mjs`, `tools/snapshots.mjs` | The committed answers and `cargo xtask frozen --oracle` / `cargo xtask bless --from rust` replace them. |
| `tools/rust-*.mjs`, `tools/vector-*.mjs`, `tools/vendor-*.mjs`, `tools/benchmark-loadouts.mjs`, `tools/capture-default-build.mjs`, `tools/body-accounting.mjs`, `tools/test-fast.mjs` | Deleted; no Rust equivalent and none needed (the generators read `src/` and `vendor/`). |
| `tools/mem-cap.mjs`, `tools/rust-mutate.mjs` | Already replaced by `cargo xtask mutate` (the memory cap is inside it; `cargo xtask --print-limits` is its own probe). |

**Before deleting `tools/gate-timings.json`'s directory:** move the file to
`rust/gate-timings.json`, and update `rust/xtask/src/gate.rs` (two `repo_root().join("tools/gate-timings.json")`
sites) and this repo's docs. That is a source change, so it belongs to the
deletion commit, not to stage E.

## 6. Obsolete Rust test files

| Path | Why it goes |
|---|---|
| `rust/dfo-cli/tests/oracle_key.rs` | It copies `bin/`, `src/`, `vendor/` and `package.json` and spawns `node -e`; it is the JavaScript output cache's own test. It cannot run once those trees are gone (`copied_js_tree`, lines 71-79; `package.json` at 78/144/152). |
| `rust/dfo-core/tests/planner_oracle.mjs`, `rust/dfo-core/tests/probe_oracle.mjs`, `rust/dfo-core/tests/sidebar_oracle.mjs` | The three dfo-core JS oracle scripts. Their stdout is committed in `rust/tests/frozen/oracle/`; the scripts themselves only matter for `DFO_CORE_ORACLE=live`. |

`rust/dfo-core/tests/*_oracle.mjs` are named in **11** tracked files: the three
scripts themselves, `rust/dfo-core/src/probe.rs` (comments),
`rust/dfo-core/tests/{common/oracle.rs,planner_mutants.rs,probe.rs,sidebar.rs}`
(the `oracle_lines("…", "tests/…_oracle.mjs")` argument), `rust/tests/frozen/README.md`,
`rust/tests/frozen/oracle/README.md`, `tools/gate.mjs`, `tools/oracle-freeze.mjs`.
The Rust tests pass the script **path** as a string; `tests/common/oracle.rs`'s
`oracle_lines` uses it only to name the answer in a failure message and, with
`DFO_CORE_ORACLE=live`, to run it. After the deletion the path is a dead
string — keep the call (a smaller change) or drop the parameter (a Rust edit);
either way `oracle_key.rs` and the `.mjs` files must go.

## 7. Files that must be edited before or in the deletion commit

These are **not** deleted, but their behaviour depends on what is deleted, so the deletion is not green until
each is decided. Every path in sections 1-6 that something else names is one of these eight.

1. **`rust/dfo-cli/tests/oracle_key.rs`** — deleted (section 6). It is the only test that copies `bin/`, `src/`,
   `vendor/` and `package.json`, so nothing else loses its subject with it.
2. **`rust/dfo-cli/tests/common/oracle.rs`** — its `js_tree()`, `code_fingerprint()` and `js_batch()` read `bin/`,
   `src/`, `vendor/`, `package.json` and spawn `node`. Under the default replay they never run (the snapshot
   answers), but the code path is dead and `Command::new("node")` remains. Either leave it as the live tier's dormant
   code (it fails loudly if selected) or remove the live tier; that is a design decision for the deletion commit.
3. **`rust/dfo-cli/tests/cli_hardening.rs:309,359`** — `repo_root().join("bin").join("dfo-dps.js")` in two tests.
   Both sides go through `common::js_custom`, which under the default replay answers from the committed snapshot and
   spawns nothing, so the path is only used by the live tier; the `HOME` test guards its JS half with
   `common::live_js()` (`:410`). Verify the two pipe tests still take the replay branch after the deletion and note it
   in the commit message.
4. **`rust/xtask/src/lib.rs:271`** — `js_present()`; harmless once `src/` is gone (it answers false), and
   `snapshots.rs:722` then refuses `--from js`. Keep: it makes the refusal explicit.
5. **`rust/xtask/src/gate.rs:249,260`** — `tools/gate-timings.json`. **Move** the file to `rust/gate-timings.json`
   and update these two paths, or the gate silently loses its queue ordering.
6. **`rust/xtask/src/dist.rs:164-179`** — compares `rust/dist-pins/*` with `vendor/dist-pins/*`; already guarded by
   `vendor.exists()`, so it skips once `vendor/` is gone. No edit needed, but the `rust/dfo-core/tests/ported_dist_pins.rs`
   scan must still find its citations: its floor is met by `CHANGELOG-MECHANICS.md` and `rust/BUILD-14631.md` once
   `test/` is gone (its own header says so). Run `cargo xtask dist` after the deletion.
7. **The untracked pre-push hook** — `<primary checkout>/.git/hooks/pre-push` runs `npm test` and
   `npm run -s vendor:verify`. Both go with the JavaScript. Replace it with `docs/after-removal/pre-push.sample`
   (it gates the pushed worktree and runs `cargo xtask gate`) or delete it. It is not in `git ls-files`, so no other
   list covers it.
8. **The documents** — `README.md`, `docs/USAGE.md`, `rust/README.md`, `rust/FORGE-API.md`, `METHOD.md`,
   `docs/SOURCES.md`, `docs/LOADOUT-BENCHMARK.md`: apply the versions under `docs/after-removal/` (`APPLY.md`).
   `NOTICE` is edited in place instead (section 8).

## 8. Licence and attribution that must survive

- **`LICENSE`** — DFO Forge's own MIT text. Keep, unedited.
- **`NOTICE`** — carries the upstream DFO Online MIT text (`Copyright (c) 2026
  Lattymoy`) and the Daggerfall Unity MIT text (`Copyright (c) 2009-2023
  Daggerfall Workshop`), plus the trademark paragraph. It also states that the
  `vendor/firmament` and `vendor/enchanting` data came from the same snapshot
  and that `rust/dfo-core/src/generated` is derived from it. **Keep the file and
  its two upstream notices.** Two sentences in it name files the deletion
  removes, and both must be rewritten in the deletion commit, not deleted:
  1. the generator clause — "derived from it by `tools/rust-data.mjs`" —
     becomes "derived from it by the generator that was removed with the
     JavaScript; the committed files are the record";
  2. the derivation clause naming **this project's own `src/*.js` modules** —
     "the values read from this project's own src/*.js modules, some of which
     restate Daggerfall Unity's formulas (attributed above)". Those modules are
     the project's own MIT code (`LICENSE`), not upstream's, so their
     attribution is to this project and the Daggerfall Unity notice above; after
     the deletion the tables have no JS source left to point at. Reword to say
     the values were read from those modules **while they existed** (the
     `last-js` tag), and keep the Daggerfall Unity attribution, which is the
     part with a licence obligation. Do **not** drop the sentence: it is the
     only place that says part of the generated tables restates DFU formulas.
  Deleting `src/` does not remove any obligation — the MIT text stays in force
  for the code that was distributed at `last-js` — but `NOTICE` must not name a
  path a reader cannot open without explanation.
- **`THIRD-PARTY-NOTICES`** — new in stage E. The Rust crates linked into
  `dfo-forge`, verbatim texts from the local registry, with
  `rust/dfo-cli/tests/third_party_notices.rs` proving the list matches
  `rust/Cargo.lock`'s runtime closure. Ship it with every binary release.
- **`vendor/upstream/a3eb1605/LICENSE.upstream`** — the upstream MIT text and
  **four** further notices the upstream file carries: Daggerfall Unity,
  **OpenTESArena** (`Copyright (c) 2016-2026 The OpenTESArena Developers`, for
  `src/formats/arenaCityData.js` and `src/formats/arenaExe.js`), the **French
  grammar processor** (`Copyright (C) 2025 Daneel53`, for
  `src/systems/grammar/frenchGrammar.js`), and the trademark/data paragraph.
  None of those four modules is in the vendored subset (`git ls-files vendor |
  grep -E 'arenaCityData|arenaExe|frenchGrammar'` is empty) and none is ported
  to Rust (`grep -rn 'OpenTESArena\|frenchGrammar' rust/` is empty), so
  deleting `vendor/` loses **no** text this project relies on. Record that check
  in the deletion commit's message. If a future port takes an Arena or grammar
  reader, re-read `LICENSE.upstream` at the `last-js` tag first.
- **`vendor/firmament/README.md`** and **`vendor/enchanting/README.md`** carry no
  licence text of their own; their data is covered by the upstream MIT notice in
  `NOTICE`, which names both directories. When the directories go, `NOTICE`
  must keep naming them as the source (it already does; see the APPLY note for
  `tools/rust-data.mjs`).
- **`rust/BUILD-14631.md`** — says `rust/dist-pins/0.1.14631.json` was "copied
  byte for byte from `vendor/dist-pins/0.1.14631.json` while that tree existed".
  That sentence is already past-tense and stays true; keep it, because it is the
  provenance of a pin that the `dist:` citations rest on.
- **`CHANGELOG-MECHANICS.md`** — the GEAR-14631 / BRAND-14631 entries cite
  `dist:` chunk hashes and `test/build14631.test.js`. Keep the entries (the
  `dist:` citations are checked by `cargo xtask dist --check`); the
  `test/build14631.test.js` mention becomes history, like every other `test/`
  citation, and that is acceptable for a changelog.

## 9. What must still happen BEFORE deletion (found in stage E, not done)

These are prerequisites the deletion depends on. Each is a real block, with the
evidence that makes it one:

1. **Create the `last-js` tag on the deletion's parent commit** — the commit that
   still holds `src/`, `test/`, `tools/` and `vendor/`. Several of the applied
   documents say to read a cited file there. **No tag exists today:**
   `git tag -l` prints nothing and `<primary checkout>/.git/refs/tags` is
   empty. Without it the `last-js` sentence sends a reader nowhere.
2. **Move `tools/gate-timings.json` to `rust/gate-timings.json`** and update
   `rust/xtask/src/gate.rs:249,260`. The gate reads it from the directory the
   deletion removes; deleting the file silently costs the queue ordering.
3. **Decide the dormant live tier** in `rust/dfo-cli/tests/common/oracle.rs`:
   keep it (documented, but it hashes a deleted tree and can spawn `node`) or
   remove it. `Command::new("node")` is at `:219` and `:1483`;
   `code_fingerprint()` walks `bin/`, `src/`, `vendor/` and `package.json`.
   `oracle_key.rs` (deleted with the JS) is the only test that exercises it
   directly.
4. **A green pre-deletion run recorded.** Stage E ran
   `node tools/gate.mjs rust --quick` (cargo test 614 passed, 0 failed),
   `node tools/gate.mjs isolated` (789 tests, no Node spawn) and `npm test`
   (900 pass). Re-run all three on the exact deletion parent and put the result
   in the deletion commit message, so the before/after pair exists.
5. **Apply the documents** in `docs/after-removal/` (`APPLY.md`) in the same
   commit as the deletion, and **replace the installed pre-push hook**. The live
   hook is in the primary checkout's `.git/hooks/pre-push` (this worktree's
   `.git` is a file) and runs `npm test` + `npm run -s vendor:verify`; both die
   with the JavaScript, so every push would fail after the deletion. Use
   `pre-push.sample` (it runs `cargo xtask gate`), or delete the hook.
6. **A release artifact carries `LICENSE`, `NOTICE` and
   `THIRD-PARTY-NOTICES`.** The test proves the list is complete, but nothing
   yet builds a tarball or checksum; if a release is cut, the three files must
   be in it.
7. **The notices move with `rust/Cargo.lock`.** The test fails on a moved crate;
   after a dependency change, regenerate the notice lines and texts, not just
   the version number.
8. **`NOTICE`'s stale generator sentence** (section 8) is edited in the deletion
   commit; until then it names `tools/rust-data.mjs`, which still exists.

## 10. What must be true after the deletion

- `git ls-files src bin test tools vendor package.json` lists nothing.
- `cd rust && cargo xtask gate` passes with no `node` on PATH (the gate already
  builds such a PATH for the tests).
- `grep -rn 'Command::new("node")\|bin/dfo-dps\.js\|tools/.*\.mjs' rust/ --include=*.rs`
  finds only comments and the dormant live tier in
  `rust/dfo-cli/tests/common/oracle.rs` (decision in section 7, item 3).
- `cargo test -p dfo-cli --test third_party_notices` passes, and
  `THIRD-PARTY-NOTICES` is in the release notes/artifacts.
- `NOTICE` still carries both upstream MIT texts; `LICENSE` is unchanged.

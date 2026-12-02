# What was deleted when the JavaScript went (APPLIED)

**This list has been applied.** The deletions below are staged in the working tree, the documents were copied over their
originals, and `cargo xtask gate` passes with no JavaScript and no `node`. This file is now the record of what the removal
did and why, not a to-do list. The pre-removal tree is the `last-js` tag (an annotated tag on the commit that last held
the JavaScript), and `js-main-keep` keeps that same tree on a branch.

The paths below are as they stood at `086cb09` (branch `rust-rewrite`, the stage-E head after the wear / safety /
ported-test commits). The count next to a directory was its tracked file count from `git ls-files`.

The gate was run **before** deleting, so the red/green pair exists:

```bash
cd rust && cargo xtask gate
```

Then the list was deleted and it was run again. A green gate after the deletion is
the proof the deletion was safe **only because section 7 was done too**: the Rust
suite never reads these paths at run time, but eight places *name*, *hash* or
*compare* them — the snapshot cache key (`tests/common/oracle.rs`), the `--from js`
refusal (`xtask/src/snapshots.rs`), the cli-hardening paths, the gate's timings file
(now `rust/gate-timings.json`, moved in stage E), the dist-pin comparison
(`xtask/src/dist.rs`), the dist citation scan, an untracked hook, and the documents.
Section 7 lists each with what breaks if it is skipped; section 8 is the licence
side; section 9 lists what stage E settled and what still needed the user.

## 1. JavaScript source, CLI and package files

| Path | Files | What it is |
|---|---:|---|
| `src/` | 38 | The JavaScript model, CLI and page writers (`save.js`, `cli.js`, `model.js`, …). **Deleted.** |
| `bin/dfo-dps.js` | 1 | The JavaScript CLI entry point (`package.json`'s `bin`). **Deleted.** |
| `package.json` | 1 | The npm package: `bin`, `scripts` (`test`, `benchmark`, `vendor:*`), `engines.node`. **Deleted.** |

References that had to be gone from the tree first (or that died with the path):

- `package.json` was read by `rust/dfo-cli/tests/common/oracle.rs` and
  `rust/dfo-cli/tests/oracle_key.rs`; `oracle_key.rs` read the JavaScript
  tree's `bin/`, `src/`, `vendor/` and `package.json` (`:75-79`, `:142-149`).
  Both files carried the JavaScript-oracle cache; `oracle_key.rs` went in section
  6, and `package.json` is now only hashed by the dead live tier, which
  `require_javascript()` refuses before it gets there.
- `src/save.js`'s existence was the switch: `rust/xtask/src/lib.rs:270`
  (`js_present()`), used by `rust/xtask/src/snapshots.rs:722` to refuse
  `bless --from js`. It answers false, so the refusal fires with its reason.
- `bin/dfo-dps.js` was named in **41 tracked files** (`git grep -l bin/dfo-dps.js | wc -l`),
  including `src/`, `bin/`, `test/` and `tools/`. Outside those four trees it was
  named by `README.md`, `docs/USAGE.md`, `docs/after-removal/*`, `package.json`,
  `rust/README.md`, `rust/dfo-cli/src/main.rs` (comments only), the two pipe
  tests in `rust/dfo-cli/tests/cli_hardening.rs` (`:599`, `:649`) and the
  differential headers of 27 `rust/dfo-cli/tests/*.rs` files. The test headers
  are comments and stay accurate only if the snapshot harness keeps answering
  the same calls; see APPLY.md's note.
- **`dfo-forge`** (the tracked root launcher script, not the binary) named
  `node bin/dfo-dps.js` in its header comment and in its "cargo not found"
  message. **Stage E reworded both** (the comment drops the reference; the
  message now says "install Rust … and run this script again"), so the script no
  longer points at a path the deletion removes. Keep the file: it is the
  `./dfo-forge` entry point the README documents. No other tracked file needs an
  edit for it.

## 2. The historical benchmark artifacts

| Path | Files | What it is |
|---|---:|---|
| `docs/charts/` | 11 | The benchmark's SVG charts (historical). **Deleted.** |
| `docs/benchmark/` | 7 | `RESULTS.md`, `results.json`, `HISTORICAL.md` and four CSVs (historical: the benchmark is dropped, not ported). **Six deleted, `HISTORICAL.md` kept.** |

`docs/LOADOUT-BENCHMARK.md` and `docs/benchmark/HISTORICAL.md` were kept: they are the method's record and the pointer that
says the directory is history. With the artifacts gone, they are the only record left. Nothing under `rust/` reads any of
these files.

## 3. The JavaScript test suite

| Path | Files | What it is |
|---|---:|---|
| `test/` | 111 | 94 `test/*.test.js` files, the 16 `test/harness/*` oracle harness files, and `test/fixtures/defaultFlip14512.json`. |

- 71 tracked files outside `test/`, `src/` and `vendor/` mention a `test/...js`
  path (`git grep -l 'test/.*\.js' -- ':!test' ':!src' ':!vendor'`).
  They are history and citations: `README.md`, `docs/SOURCES.md`,
  `docs/LOADOUT-BENCHMARK.md`, `CHANGELOG-MECHANICS.md`, `package.json`,
  `docs/after-removal/*`, `rust/PORTED-TESTS.md`, `rust/WAIVERS.md`,
  `rust/FORGE-API.md`, `rust/README.md`, `rust/BUILD-14631.md`, the 47
  `rust/dfo-core/tests/ported_*` and `gear_14631` headers that say what each
  ported test replaced, `rust/dfo-cli/tests/oracle_key.rs` and
  `ported_cli_usage.rs`, and `rust/dfo-core/tests/probe_oracle.mjs`. Those are
  prose, not reads.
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
| `tools/gate-timings.json` | **Already copied** to `rust/gate-timings.json` in stage E, and `rust/xtask/src/gate.rs` reads `rust/gate-timings.json` now (`recorded_timings`, `write_timings`); deleting `tools/gate-timings.json` is safe, but the two files must stay byte-identical until it goes (see APPLY.md). |
| `tools/js-isolation-check.mjs` | Deleted. Its proof lives in the gate's PATH (only `sh` and `head`), and it must not outlive the JS. |
| `tools/oracle-freeze.mjs`, `tools/snapshots.mjs` | The committed answers and `cargo xtask frozen --oracle` / `cargo xtask bless --from rust` replace them. |
| `tools/rust-*.mjs`, `tools/vector-*.mjs`, `tools/vendor-*.mjs`, `tools/benchmark-loadouts.mjs`, `tools/capture-default-build.mjs`, `tools/body-accounting.mjs`, `tools/test-fast.mjs` | Deleted; no Rust equivalent and none needed (the generators read `src/` and `vendor/`). |
| `tools/mem-cap.mjs`, `tools/rust-mutate.mjs` | Already replaced by `cargo xtask mutate` (the memory cap is inside it; `cargo xtask --print-limits` is its own probe). |

## 6. Obsolete Rust test files

| Path | Why it goes |
|---|---|
| `rust/dfo-cli/tests/oracle_key.rs` | It copies `bin/`, `src/`, `vendor/` and `package.json` and spawns `node -e`; it is the JavaScript output cache's own test. It cannot run once those trees are gone (`copied_js_tree`, lines 71-79; `package.json` at 78/144/152). |
| `rust/dfo-core/tests/planner_oracle.mjs`, `rust/dfo-core/tests/probe_oracle.mjs`, `rust/dfo-core/tests/sidebar_oracle.mjs` | The three dfo-core JS oracle scripts. Their stdout is committed in `rust/tests/frozen/oracle/`; the scripts themselves only matter for `DFO_CORE_ORACLE=live`. |

`rust/dfo-core/tests/*_oracle.mjs` are named in **16** tracked files
(`git grep -l '_oracle\.mjs' | wc -l`): the three
scripts themselves, `rust/dfo-core/src/probe.rs` (comments),
`rust/dfo-core/tests/{common/oracle.rs,planner_mutants.rs,probe.rs,sidebar.rs}`
(the `oracle_lines("…", "tests/…_oracle.mjs")` argument), `rust/tests/frozen/README.md`,
`rust/tests/frozen/oracle/README.md`, `rust/tests/frozen/oracle/MANIFEST`,
`rust/README.md`, `rust/FORGE-API.md`, `docs/after-removal/APPLY.md`,
`docs/after-removal/DELETE.md`, `tools/gate.mjs`, `tools/oracle-freeze.mjs`.
The Rust tests pass the script **path** as a string; `tests/common/oracle.rs`'s
`oracle_lines` uses it only to name the answer in a failure message and, with
`DFO_CORE_ORACLE=live`, to run it. After the deletion the path is a dead
string — keep the call (a smaller change) or drop the parameter (a Rust edit);
either way `oracle_key.rs` and the `.mjs` files must go.

## 7. Files that had to be edited before or in the deletion commit

These are **not** deleted, but their behaviour depended on what was deleted, so the deletion was not green until each was
decided. Every path in sections 1-6 that something else names is one of these eight.

1. **`rust/dfo-cli/tests/oracle_key.rs`** — deleted (section 6). It was the only test that copied `bin/`, `src/`,
   `vendor/` and `package.json`, so nothing else lost its subject with it.
2. **`rust/dfo-cli/tests/common/oracle.rs`** — its `js_tree()`, `code_fingerprint()` and `js_batch()` read `bin/`,
   `src/`, `vendor/`, `package.json` and spawn `node`. Under the default replay they never run (the snapshot
   answers), but the live tier is dead code and `Command::new("node")` remains (`:219`, `:1483`). **Decision, taken:**
   the live tier is kept as documented dead code, and `require_javascript()` now refuses `DFO_ORACLE=live|off|use|fresh`
   up front with the reason, so a selected live run fails loudly instead of dying on a missing file. (`record` is not
   refused there: the store's record mode is generic and a local test drives it with a `/bin/sh` oracle; `--from js` is
   refused by `xtask` instead.) The same holds for `rust/dfo-core/tests/common/oracle.rs` (its own live oracle runner,
   which now asserts the script exists before spawning).
3. **`rust/dfo-cli/tests/cli_hardening.rs:599,649`** — `repo_root().join("bin").join("dfo-dps.js")` in two tests.
   Both sides go through `common::js_custom`, which under the default replay answers from the committed snapshot and
   spawns nothing, so the path is only used by the live tier; the `HOME` test guards its JS half with
   `common::live_js()` (`:700`). Confirmed: both pipe tests take the replay branch, and the gate passes.
4. **`rust/xtask/src/lib.rs`** — `js_present()`; harmless once `src/` is gone (it answers false), and
   `snapshots.rs` refuses `--from js` with that reason. Kept: it makes the refusal explicit.
5. **`rust/xtask/src/gate.rs`** — **done in stage E**: the file is `rust/gate-timings.json`, and `recorded_timings`
   and `write_timings` both read `crate::rust_dir().join("gate-timings.json")`. `tools/gate-timings.json` went with its
   directory; the two copies stayed byte-identical until then.
6. **`rust/xtask/src/dist.rs:163-179`** — compares `rust/dist-pins/*` with `vendor/dist-pins/*`; already guarded by
   `vendor.exists()`, so it skips now that `vendor/` is gone. No edit was needed, and the
   `rust/dfo-core/tests/ported_dist_pins.rs` scan still finds its citations (`CHANGELOG-MECHANICS.md` and
   `rust/BUILD-14631.md` carry them; that test's own header says so).
7. **The untracked pre-push hook** — `<primary checkout>/.git/hooks/pre-push` ran `npm test` and
   `npm run -s vendor:verify`. Both went with the JavaScript. Replace it with `docs/after-removal/pre-push.sample`
   (it gates the pushed worktree and runs `cargo xtask gate`) or delete it. It is not in `git ls-files`, so no other
   list covers it. **Still the user's to do** (the sample is not installed).
8. **The documents** — `README.md`, `docs/USAGE.md`, `rust/README.md`, `rust/FORGE-API.md`, `METHOD.md`,
   `docs/SOURCES.md`, `docs/LOADOUT-BENCHMARK.md`: the versions under `docs/after-removal/` were copied over them
   (`APPLY.md`). `NOTICE` was edited in place instead (section 8).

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

## 9. What still had to happen before deletion (state at the stage-E head `086cb09`)

These were the prerequisites the deletion depended on. Each is a real block, with the evidence that made it one, and the
status line now says what was done. All were closed before the deletion was applied.

1. **Create the `last-js` tag on the deletion's parent commit** — the commit that
   still holds `src/`, `test/`, `tools/` and `vendor/`. Several of the applied
   documents say to read a cited file there. **Done by the user**: the annotated
   `last-js` tag points at `29a4df1`, and `js-main-keep` keeps the same tree on
   a branch (neither is pushed).
2. **Move `tools/gate-timings.json` to `rust/gate-timings.json`. DONE.** The
   copy was committed-as-untracked before this change
   (`rust/gate-timings.json`, byte-identical to `tools/gate-timings.json`) and
   `rust/xtask/src/gate.rs` reads it from `rust/`. `tools/`'s original went with
   the directory; nothing else read it.
3. **Decide the dormant live tier** in `rust/dfo-cli/tests/common/oracle.rs`.
   **Decision: keep it as documented dead code, and refuse it loudly.**
   `Command::new("node")` is at `:219` and `:1483`;
   `code_fingerprint()` walks `bin/`, `src/`, `vendor/` and `package.json`, all
   gone. `require_javascript()` now refuses `DFO_ORACLE=live|off|use|fresh` and
   `record` with the reason, so a selected live run fails up front.
   `rust/dfo-core/tests/common/oracle.rs` has the same shape for the three core
   scripts, and its live runner now asserts the script exists first.
4. **A green pre-deletion run recorded.** Stage E ran `cargo xtask gate` at this
   head: **1043 passed, 0 failed**, 1 ignored, 138 suites, snapshot coverage
   1548 stored calls, `cargo test -p xtask` green, `cargo fmt`/`clippy` clean.
   (The JavaScript tier the stage-E note quoted — `npm test` 900 pass — is the
   suite the deletion removed; it was not re-run here.) The post-deletion gate in
   section 10 is the other half of that pair.
5. **Apply the documents** in `docs/after-removal/` (`APPLY.md`) in the same
   commit as the deletion, and **replace the installed pre-push hook**. The live
   hook was in the primary checkout's `.git/hooks/pre-push` (this worktree's
   `.git` is a file) and ran `npm test` + `npm run -s vendor:verify`; both died
   with the JavaScript, so every push would have failed after the deletion. The
   documents were applied; **installing `pre-push.sample` (or deleting the old
   hook) is still the user's step**, because it is installed and untracked.
6. **A release artifact carries `LICENSE`, `NOTICE` and
   `THIRD-PARTY-NOTICES`.** The test proves the list is complete, but nothing
   builds a tarball or checksum; if a release is cut, the three files must be in
   it.
7. **The notices move with `rust/Cargo.lock`.** The test fails on a moved crate;
   after a dependency change, regenerate the notice lines and texts, not just
   the version number.
8. **`NOTICE`'s stale generator sentence** (section 8) was edited in the deletion
   commit; until then it names `tools/rust-data.mjs`, which still exists.
9. **The text/output fixes (`TEXT-14631`) are in this tree already.** The gear
   law's labels, the build id in `build --json` / the report ruleset and the
   doctor pin line, the Axe/Blunt and Short Blade citations, the set-bonus note
   and the "live game" wording are applied in both the JavaScript and the Rust,
   and the CLI snapshots were re-recorded from the JavaScript with
   `--moved`/`--reason TEXT-14631` (see `rust/dfo-cli/tests/snapshots/MANIFEST`).
   After the deletion those same labels live only in the Rust and the committed
   snapshots.

   **14512 output moved too, and that is the owner's decision: cosmetic or
   additive only.** Three things a 14512 card or page now carries where HEAD did
   not: `build --json`'s `ruleset.build` (ADDED), the report ruleset's ` / build N`
   suffix (ADDED), and the breakdown row label `mastery / gear` -> `Mastery`
   (RENAMED for both builds; the label had to be one wording, or the JS and the
   Rust disagreed in one of the two cases). `doctor`'s ` | build 14631` suffix is
   build-independent: it reads no `--game-build`. No measured value changed.

   **Proof** (decoded answers at HEAD vs this tree; the snapshots were recorded
   from JS with `cargo xtask bless --from js`: 14 targets, 55 test cases, 396
   changed calls): every changed call was normalised for the declared cosmetic
   changes only — the `Mastery` label and its note, the `ruleset.build` key, the
   ` / build N` and ` | build N` suffixes, the `--game-build` help wording, the two
   reworded theory sentences, and table column padding (a wider label re-pads every
   row). After that normalisation **all 396 calls are byte-identical**, so nothing
   else moved. The reworded sentences only DROP figures they no longer need (HEAD's
   14631 gear sentence quoted the 0.44 conversion that build does not do); they
   invent no number. The HTML pages differ by exactly the inserted ` / build N`
   (a common-prefix/suffix trim shows nothing else).

   The JavaScript's own 14512 evidence moved with it, for the same reason:
   `test/fixtures/defaultFlip14512.json` re-captured `build`, `build-text`,
   `theory-text` and `report` (the four cases that print the label or a page),
   `test/defaultBuild.test.js`'s title, and
   `rust/dfo-cli/tests/ported_cli_usage.rs`'s frozen digest (which is the JS's
   bytes). Each is the JS's own output, not a hand edit.

   **Which recorded targets contain a 14512 case** (a stored call whose argv has
   `--game-build 14512`): eight files, 37 such calls, 17 cases. Four moved, and
   their 14512 calls differ only by the label/key/suffix above: `build`
   (`build_theory_text_matches_the_js_cli`, `build_theory_json_matches_the_js_cli`),
   `cli_theory` (`the_shipped_build_moves_the_cap_sheet_and_the_formula_cap_row`),
   `cli_report` (`report_threads_the_shipped_build_into_the_page`) and `game_build`
   (`the_commands_that_price_a_card_read_it`,
   `the_gear_heavy_card_moves_and_carries_the_add`,
   `the_theory_card_moves_with_the_build`). Four more hold 14512 calls and are
   byte-identical: `objective` (`the_shipped_build_reaches_the_objective_scenarios`),
   `planner_shortlist` (two cases), `planners` (four) and `planners_slow` (three),
   so the 14512 numbers are provably untouched there. The other 29 recorded
   targets read no 14512 call. The 14512
   text digest in `rust/dfo-cli/tests/ported_cli_usage.rs` is the JS's own bytes
   and moved for the label alone (`271f99f4…489c` -> `a95ba758…a9b7`).

## 10. What must be true after the deletion

All of these hold in the applied tree (the post-deletion gate below is the proof):

- `git ls-files src bin test tools vendor package.json` lists nothing.
- `cd rust && cargo xtask gate` passes with no `node` on PATH (the gate already
  builds such a PATH for the tests).
- `grep -rn 'Command::new("node")\|bin/dfo-dps\.js\|tools/.*\.mjs' rust/ --include=*.rs`
  finds only comments and the dormant live tier in
  `rust/dfo-cli/tests/common/oracle.rs` (decision in section 7, item 2), which
  `require_javascript()` refuses before it can spawn. It also names
  `rust/dfo-core/tests/common/oracle.rs`.
- `cargo test -p dfo-cli --test third_party_notices` passes, and
  `THIRD-PARTY-NOTICES` is in the release notes/artifacts.
- `NOTICE` still carries both upstream MIT texts; `LICENSE` is unchanged.

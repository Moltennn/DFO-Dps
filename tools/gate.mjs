#!/usr/bin/env node
/*
 * tools/gate.mjs - the project gates as single commands, with compact output.
 *
 * The Rust gate itself is `cargo xtask gate` (rust/xtask). This file stays the door the docs and older invocations use:
 * while `src/save.js` exists it runs the JavaScript-tier checks AROUND the xtask gate, and once the JavaScript is gone it
 * forwards and says which checks it skipped and why.
 *
 *   node tools/gate.mjs js [--no-game]          npm test, then vendor:verify
 *   node tools/gate.mjs rust                    the JavaScript tier (rust-data --check, oracle --check, snapshots --check,
 *                                               rust-vectors, frozen --check — each skipped with a printed reason once
 *                                               src/ is gone), then `cargo xtask gate` (the generated-table lock, the
 *                                               frozen sample and oracle MANIFESTs, the snapshot seal and coverage, cargo
 *                                               fmt --check, cargo clippy, and the suite one process per test with the
 *                                               frozen answers replayed and no Node on the tests' PATH), then
 *                                               `cargo test -p xtask` for the tool's own command-line checks.
 *   node tools/gate.mjs oracle [--write]        compare (or re-record) rust/tests/frozen/oracle with tools/oracle-freeze.mjs
 *   node tools/gate.mjs isolated                prove the suite reads no src/, bin/, test/ or vendor/ and spawns no Node
 *   node tools/gate.mjs freeze [--write]        frozen --verify, rust-vectors, then regenerate the sample into a scratch
 *                                               directory and prove it is byte-identical (no file in rust/ is written).
 *                                               Needs the JS generators; with src/ gone it runs `cargo xtask frozen` and
 *                                               refuses --write, pointing at `cargo xtask frozen --update --reason ID`.
 *   node tools/gate.mjs all                     js, then rust (when rust/ exists on this branch)
 *   node tools/gate.mjs mutate <file> --tests a,b [--count N] [--seed S] [--lines a-b] [--jobs J] [--max-mem SIZE]
 *                                               `cargo xtask mutate`: lists the mutants the tests do NOT kill; every
 *                                               run is memory-capped, and there is no uncapped mode. The tier comes from
 *                                               DFO_VECTORS_DIR; an inherited DFO_FROZEN_DIR is cleared. --full and
 *                                               --no-mem-cap are refused by name.
 *   node tools/gate.mjs --help
 *
 * Why this exists: an agent whose shell allowlist is per command cannot run `cd rust && cargo test 2>&1 | grep ...`
 * (every piece of a chain must be allowed, and the denial does not say which piece). One allowed command,
 * `node tools/gate.mjs *`, runs the whole chain here, without a shell, and prints one line per step plus the first
 * failures. Exit code: 0 all steps passed, 1 a step failed, 2 usage.
 *
 * JavaScript-tier flags (they need `src/`; with it gone the run FAILS rather than passing on skipped checks):
 *   --fresh        rust: regenerate the golden vectors even when their inputs are unchanged (cached by input hash)
 *   --live         rust: run the suite against the real JavaScript instead of the frozen answers
 *   --no-oracle    rust: the older spelling of --live (a plain spawn, no output cache)
 *   --spot F       rust: fraction of output-cache hits re-run against real JS and compared (0.05 default, 0.25 before a
 *                  push); a mismatch fails the gate. A spot check needs the real JS, so it selects the live tier.
 *   --oracle-dir D rust: the JS-oracle cache directory (default the primary checkout's `.cache/oracle`)
 *   --keep-oracle-stats  rust: keep the per-call stats file (deleted by default)
 *   --real-spells  the opt-in local tier: generators and tests read the launcher's real SPELLS.STD (DFO_REAL_SPELLS=1)
 *   --snapshots    rust: kept for old invocations; the committed snapshots are the default, this only holds the old
 *                  PATH restriction (sh and head only). Record: `cargo xtask bless`.
 *
 * Flags the two tiers share (forwarded to `cargo xtask gate`):
 *   --test-jobs N  how many tests run at once (default about 1.2 x the core count; one process per TEST). At least 1.
 *   --quick        skip the heavy test suites by full path, print each skipped path; the JavaScript-tier checks (vectors,
 *                  frozen --check) still run
 *   --tests a,b    run only these test targets; a name that matches nothing fails
 *   --record-timings  write each test binary's measured seconds to tools/gate-timings.json, which orders later queues
 *                  longest-first
 *   --keep-going   do not stop at the first failing step
 *   --full         also run the opt-in slow tier (PLANNERS_SLOW=1: the sampled loadout/real-dps planner cases)
 *   --no-game      run as a machine without the game's SPELLS.STD (js: an empty HOME; rust, Linux: an empty
 *                  XDG_CONFIG_HOME). Spell tests use the synthetic book; see test/harness/spellbook.mjs
 *   --lines N      how many lines of a failure to show (default 25)
 */
import { spawn, spawnSync, execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';import { availableParallelism, tmpdir } from 'node:os';
import { delimiter, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { randomUUID } from 'node:crypto';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const rustDir = join(root, 'rust');
/** True while the JavaScript the generators read still exists. Its absence is the frozen-answer tier: the committed
 *  sample, snapshots and oracle answers are what the tests replay, so the JS-derived gate steps step aside and say so. */
const jsPresent = () => existsSync(join(root, 'src', 'save.js'));
const argv = process.argv.slice(2);

/** Parallel work this run may use. `availableParallelism()` counts ALLOWED cpus; a cgroup quota can be lower, and
 *  starting more work than the quota just adds contention (this host under a game: 8 allowed, quota 6). The quota can be
 *  set on any ancestor scope, so walk up from this process's own cgroup. */
function usableCores() {
  const cpus = availableParallelism();
  let group = '';
  try {
    group = (/^0::(.*)$/m.exec(readFileSync('/proc/self/cgroup', 'utf8')) ?? [])[1] ?? '';
  } catch {}
  const parts = group.split('/').filter(Boolean);
  for (let i = parts.length; i >= 0; i--) {
    let quota, period;
    try {
      [quota, period] = readFileSync(join('/sys/fs/cgroup', ...parts.slice(0, i), 'cpu.max'), 'utf8').trim().split(/\s+/);
    } catch {
      continue;
    }
    if (quota === 'max') return cpus;
    const limit = Math.floor(Number(quota) / Number(period));
    return limit > 0 ? Math.min(cpus, limit) : cpus;
  }
  return cpus;
}
const flag = (name) => argv.includes(`--${name}`);
const opt = (name, def) => {
  const i = argv.indexOf(`--${name}`);
  return i < 0 ? def : argv[i + 1];
};
const maxLines = Number(opt('lines', 25));
const keepGoing = flag('keep-going');
// Every child inherits the tier (tools/rust-synth-book.mjs).
if (flag('real-spells')) process.env.DFO_REAL_SPELLS = '1';

const HELP = `usage: node tools/gate.mjs <js|rust|all|freeze|oracle|isolated|mutate> [options]   (see the header of tools/gate.mjs)`;

const strip = (s) => s.replace(/\u001b\[[0-9;]*m/g, '');
const first = (text, n = maxLines) => strip(text).split('\n').filter((l) => l.trim()).slice(0, n).join('\n');

/** Run one program (no shell). */
function run(cmd, args, { cwd = root, env = process.env, timeout = 3_600_000 } = {}) {
  const t0 = Date.now();
  const r = spawnSync(cmd, args, { cwd, env, encoding: 'utf8', timeout, maxBuffer: 256 * 1024 * 1024 });
  const secs = ((Date.now() - t0) / 1000).toFixed(1);
  const out = `${r.stdout ?? ''}\n${r.stderr ?? ''}`;
  return { status: r.error ? 127 : r.status, out, secs, error: r.error };
}

const results = [];
function report(name, ok, summary, detail) {
  results.push({ name, ok });
  console.log(`[${ok ? ' ok ' : 'FAIL'}] ${name}: ${summary}`);
  if (!ok && detail) console.log(detail.split('\n').map((l) => `       ${l}`).join('\n'));
  return ok;
}

/** The suites `--quick` skips, by the same full path `cargo test --message-format=json` reports (both crates have a
 *  `planners.rs`, so a bare name would skip the wrong one). Chosen from `--record-timings` on a warm cache: together they
 *  are most of the gate's wall time, and each one's cases are still covered by the full gate. */
const QUICK_SKIP = [
  'dfo-cli/tests/cli_loadout.rs', // the sampled loadout report + shortlist (42 JS calls)
  'dfo-cli/tests/loadout.rs', // the shortlist card/document, 1,000-trial sampler per row
  'dfo-core/tests/real_build.rs', // 7 sampled shortlist vectors, ~17 s each
  'dfo-core/tests/planner_shortlist.rs', // the eligible-pool boundary at the live build
  'dfo-cli/tests/planner_shortlist.rs', // loadout --shortlist at both builds
  'dfo-cli/tests/weapons.rs', // every weapon family priced, page + json
  'dfo-cli/tests/cli_flag_matrix.rs', // every plan template x mode
  'dfo-cli/tests/cli_tradeoff.rs', // the whole tradeoff pool per flag case
  'dfo-cli/tests/cli_imprints.rs', // the full imprint ranking, page + json
  'dfo-cli/tests/cli_enchant_plan.rs', // the plan matrices, page + json
];

// ---- parsers ----------------------------------------------------------------------------------------------------
/** node:test summary lines: "ℹ pass N" etc.; failing test names are lines starting with ✖ (deduplicated). */
function nodeTestSummary(out) {
  const text = strip(out);
  const n = (k) => Number((text.match(new RegExp(`^ℹ ${k} (\\d+)`, 'm')) ?? [])[1] ?? NaN);
  const fails = [...new Set(text.split('\n').filter((l) => l.startsWith('✖')).map((l) => l.replace(/\s*\([\d.]+ms\)\s*$/, '')))];
  return { pass: n('pass'), fail: n('fail'), skipped: n('skipped'), tests: n('tests'), fails };
}

/** cargo test: sum every "test result:" line; collect panic messages with the vector file and line. */
function cargoTestSummary(out) {
  const text = strip(out);
  let passed = 0;
  let failed = 0;
  let suites = 0;
  for (const m of text.matchAll(/test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed/g)) {
    passed += Number(m[1]);
    failed += Number(m[2]);
    suites += 1;
  }
  const lines = text.split('\n');
  const panics = [];
  for (let i = 0; i < lines.length; i++) {
    if (/panicked at/.test(lines[i])) panics.push([lines[i], lines[i + 1] ?? ''].map((l) => l.trim()).join(' | '));
    else if (/\.txt:\d+/.test(lines[i]) && !panics.includes(lines[i].trim())) panics.push(lines[i].trim());
  }
  const compile = lines.filter((l) => /^error(\[E\d+\])?:/.test(l));
  return { passed, failed, suites, panics, compile };
}

// ---- steps ------------------------------------------------------------------------------------------------------
function stepNpmTest(extraEnv = {}) {
  const r = run('npm', ['test'], { env: { ...process.env, ...extraEnv } });
  const s = nodeTestSummary(r.out);
  const ok = r.status === 0 && s.fail === 0;
  return report('npm test', ok, `${s.pass} pass, ${s.fail} fail, ${s.skipped} skipped (${r.secs}s)`,
    s.fails.slice(0, 15).join('\n') || first(r.out));
}

function stepVendorVerify() {
  const r = run('npm', ['run', '-s', 'vendor:verify']);
  const ok = r.status === 0;
  return report('vendor:verify', ok, ok ? `ok (${r.secs}s)` : `exit ${r.status}`, first(r.out));
}

function stepNode(name, args, okSummary) {
  const r = run(process.execPath, args);
  const ok = r.status === 0;
  const last = strip(r.out).split('\n').filter((l) => l.trim() && !/ExperimentalWarning|trace-warnings/.test(l)).pop() ?? '';
  return report(name, ok, ok ? `${okSummary ?? last} (${r.secs}s)` : `exit ${r.status}`, first(r.out));
}

function stepCargo(name, args, parse) {
  const r = run('cargo', args, { cwd: rustDir });
  if (parse) {
    const s = cargoTestSummary(r.out);
    const ok = r.status === 0 && s.failed === 0 && s.compile.length === 0;
    return report(name, ok, `${s.passed} passed, ${s.failed} failed in ${s.suites} suites (${r.secs}s)`,
      [...s.compile.slice(0, 6), ...s.panics.slice(0, 8)].join('\n') || first(r.out));
  }
  const ok = r.status === 0;
  return report(name, ok, ok ? `clean (${r.secs}s)` : `exit ${r.status}`, first(r.out));
}

// ---- fast paths ---------------------------------------------------------------------------------------------------
/** rust-vectors, unless its inputs are unchanged since the vectors on disk were written (--fresh forces it). The key
 *  and the shared-tree guard live in tools/vector-cache.mjs, which imports `src/save.js`: it is loaded only when the JS
 *  exists, so the frozen tier does not need it. */
async function stepVectors() {
  if (!jsPresent()) {
    return report('rust-vectors', true, 'skipped: no src/ (the JS is gone; tests read the committed sample and snapshots)');
  }
  const { vectorPlan } = await import('./vector-cache.mjs');
  const vectors = join(rustDir, 'tests', 'vectors');
  const plan = vectorPlan(root, vectors, flag('fresh'));
  if (plan.cached) {
    return report('rust-vectors', true, `cached (inputs unchanged, ${plan.want.slice(0, 10)}); --fresh regenerates`);
  }
  if (plan.want === null) {
    // The generators that read the spell file fail on their own; say so here rather than after a long run.
    return report('rust-vectors', false, "real tier: no readable SPELLS.STD (the launcher config's ARENA2), so nothing can be reused or stamped");
  }
  if (plan.link) {
    // Writing through the link would regenerate the owning tree's vectors: fail closed, regenerate there instead.
    return report('rust-vectors', false, `refusing to regenerate through ${plan.link}`);
  }
  const ok = stepNode('rust-vectors', ['tools/rust-vectors.mjs'], 'vectors written');
  if (ok) writeFileSync(plan.stamp, `${plan.want}\n`);
  return ok;
}

/** `--verify` on the committed sample: each `.txt.gz`'s sha256, decoded sha256, size and case count against MANIFEST.
 *  Cheap (27 MiB) and needs no generated vectors, so it runs before `rust-vectors`. */
function stepFrozenVerify() {
  return stepNode('frozen --verify', ['tools/vector-freeze.mjs', '--verify'], 'sample matches MANIFEST');
}

/** The three dfo-core JS oracles (`rust/tests/{planner,probe,sidebar}_oracle.mjs`): their committed answers must be what
 *  the live JS still prints, so the frozen differential cannot drift while `src/` and `vendor/` exist. */
function stepOracleCheck() {
  if (!jsPresent()) {
    return report('oracle --check', true, 'skipped: no src/ (the frozen answers are the only evidence now)');
  }
  if (flag('real-spells')) {
    return report('oracle --check', true, 'skipped: --real-spells; the frozen answers carry the synthetic book (the tests run live)');
  }
  return stepNode('oracle --check', ['tools/oracle-freeze.mjs', '--check'], 'frozen answers match the live JS');
}

/** Regenerate the sample into a scratch directory from the generated vectors and compare the bytes with the committed
 *  one: the record `rust/tests/frozen/README.md` makes must stay true. Expensive (reads all 3.9 GB), so it is the
 *  `freeze` command's job, not every gate's. */
function stepFrozenReproduce() {
  const out = mkdtempSync(join(tmpdir(), 'gate-frozen-'));
  const r = run(process.execPath, ['tools/vector-freeze.mjs'], { env: { ...process.env, DFO_FROZEN_OUT: out } });
  if (r.status !== 0) {
    rmSync(out, { recursive: true, force: true });
    return report('frozen reproduce', false, `exit ${r.status}`, first(r.out));
  }
  const committed = join(rustDir, 'tests', 'frozen');
  const names = readdirSync(committed).filter((f) => f.endsWith('.txt.gz')).sort();
  const bad = [];
  for (const name of names) {
    const a = readFileSync(join(committed, name));
    let b;
    try { b = readFileSync(join(out, name)); } catch { bad.push(`${name}: not regenerated`); continue; }
    if (!a.equals(b)) bad.push(`${name}: bytes differ`);
  }
  const manifest = readFileSync(join(committed, 'MANIFEST'), 'utf8');
  const fresh = readFileSync(join(out, 'MANIFEST'), 'utf8');
  if (manifest !== fresh) bad.push('MANIFEST differs');
  for (const name of readdirSync(out).filter((f) => f.endsWith('.txt.gz'))) {
    if (!names.includes(name)) bad.push(`${name}: regenerated but not committed`);
  }
  rmSync(out, { recursive: true, force: true });
  return report('frozen reproduce', bad.length === 0,
    bad.length ? `${bad.length} difference(s)` : `${names.length} modules byte-identical to the committed sample (${r.secs}s)`,
    bad.join('\n'));
}

/** `--check` on the sample: prove the committed sample is what the generators' output would produce now. This is the
 *  gate's JavaScript-drift check: without it a change to `src/` would leave the sample passing against answers the JS no
 *  longer gives. Cheap enough to run on every rust gate (it streams the generated text once). */
function stepFrozenCheck() {
  return stepNode('frozen --check', ['tools/vector-freeze.mjs', '--check'], 'sample matches the generators');
}

/** Measured seconds per test binary from an earlier `--record-timings` run; missing entries keep the build order. */
function recordedTimings() {
  try {
    return JSON.parse(readFileSync(join(root, 'tools', 'gate-timings.json'), 'utf8'));
  } catch {
    return {};
  }
}

// ---- JS-oracle cache ----------------------------------------------------------------------------------------------
/** The one cache directory every worktree of this repository shares, under the PRIMARY checkout's `.cache/`, so each
 *  worktree starts warm instead of paying the cold JS cost again. The key is content-only (the fixture bytes are
 *  canonicalised; `tests/oracle_key.rs` proves a fixture root at another path keys the same), so sharing is safe.
 *  A worktree knows its primary through its git common dir. */
function sharedOracleDir() {
  try {
    const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim();
    if (common) return join(dirname(common), '.cache', 'oracle');
  } catch {}
  return join(root, '.cache', 'oracle');
}

/** The cache settings the rust gate hands to every test binary (see rust/dfo-cli/tests/common/oracle.rs). The default is
 *  the frozen replay: `DFO_ORACLE=snapshot` answers every CLI JS call from `tests/snapshots/`, `DFO_CORE_ORACLE` unset
 *  replays the dfo-core answers, and PATH holds only `sh` and `head`, so nothing can spawn Node and pass by accident.
 *  `--live` (or the older `--no-oracle`) spawns the real JS instead: `--no-oracle` runs every call plainly, otherwise
 *  `--fresh` writes cache entries without reading and the default reuses them at `--spot` (0.05, the push gate 0.25,
 *  1.0 re-runs every hit). */
function oraclePlan() {
  // The frozen replay is the default. Anything that needs the real JS (`--live`, the older `--no-oracle`, `--fresh`, a
  // `--spot` check, or `--real-spells`, whose book no frozen answer carries) selects the live plan, except that an
  // explicit `--snapshots` always means the replay.
  const liveRequested = flag('live') || flag('no-oracle') || flag('fresh') || flag('real-spells')
    || opt('spot') !== undefined;
  if (flag('snapshots') || !liveRequested) {
    const dir = mkdtempSync(join(tmpdir(), 'gate-nonode-'));
    for (const name of ['sh', 'head']) {
      const at = (process.env.PATH ?? '').split(delimiter).map((p) => join(p, name)).find((p) => existsSync(p));
      if (at) symlinkSync(at, join(dir, name));
    }
    const stats = join(dir, 'stats.txt');
    return { off: false, live: false, bin: dir, dir, stats, env: { DFO_ORACLE: 'snapshot', DFO_CORE_ORACLE: 'frozen', DFO_ORACLE_STATS: stats, PATH: dir } };
  }
  const off = flag('no-oracle');
  const dir = opt('oracle-dir', sharedOracleDir());
  const stats = join(dir, `stats-${process.pid}.txt`);
  rmSync(stats, { force: true });
  mkdirSync(dir, { recursive: true });
  // `off` is set explicitly, so an inherited DFO_ORACLE=use cannot turn the cache back on.
  const env = { ...(off ? { DFO_ORACLE: 'off' } : { DFO_ORACLE: flag('fresh') ? 'fresh' : 'use', DFO_ORACLE_DIR: dir,
    DFO_ORACLE_SPOT: opt('spot', '0.05'), DFO_ORACLE_STATS: stats, DFO_ORACLE_SALT: randomUUID() }), DFO_CORE_ORACLE: 'live' };
  return { off, live: true, bin: null, dir, stats, env };
}

/** `tools/snapshots.mjs check`: every committed CLI snapshot must equal what the live JS answers now, so the replay tier
 *  cannot drift while `src/` exists. It runs the dfo-cli binaries live (`DFO_ORACLE=record` into a scratch stage) and
 *  writes nothing. Skipped by the explicit replay tier (`--snapshots`), by `--quick`, by a `--tests` narrowing, and once
 *  `src/` is gone. */
function stepSnapshotsCheck() {
  if (!jsPresent()) {
    return report('snapshots --check', true, 'skipped: no src/ (the committed snapshots are the only evidence now)');
  }
  if (flag('snapshots')) return report('snapshots --check', true, 'skipped: --snapshots is the replay tier');
  if (flag('quick') || opt('tests', undefined)) return report('snapshots --check', true, 'skipped: narrowed run');
  // tools/snapshots.mjs forces its own synthetic book (and drops DFO_REAL_SPELLS), so --real-spells still checks here.
  return stepNode('snapshots --check', ['tools/snapshots.mjs', 'check'], 'stored CLI answers match the live JS');
}

/** Every call in the MANIFEST was asked for: a removed test or a shortened one cannot leave a stale answer behind.
 *  The slow planner tier makes its calls only under `--full`. */
function stepSnapshotCoverage(stats) {
  const replayed = new Map();
  for (const line of existsSync(stats) ? readFileSync(stats, 'utf8').split('\n') : []) {
    const [tag, target, test, index] = line.split(' ');
    if (tag !== 'snap') continue;
    replayed.set(target, (replayed.get(target) ?? new Set()).add(`${test} ${index}`));
  }
  const manifest = readFileSync(join(rustDir, 'dfo-cli', 'tests', 'snapshots', 'MANIFEST'), 'utf8');
  const bad = [];
  let total = 0;
  for (const line of manifest.split('\n').filter((l) => l && !l.startsWith('#'))) {
    const [file, , count] = line.split(' ');
    const target = file.replace(/\.snap$/, '');
    if (target === 'planners_slow' && !flag('full')) continue;
    const got = replayed.get(target)?.size ?? 0;
    total += got;
    if (got !== Number(count)) bad.push(`${target}: ${got} of ${count} stored calls replayed`);
  }
  return report('snapshot coverage', bad.length === 0, `${total} stored calls replayed`, bad.join('\n'));
}

/** Read the stats file the test binaries wrote: `hit/miss/uncacheable/corrupt/spot` lines, one per JS call. */
function oracleSummary(path) {
  let text = '';
  try { text = readFileSync(path, 'utf8'); } catch { return null; }
  let hit = 0, miss = 0, uncacheable = 0, corrupt = 0, spot = 0, mismatch = 0, saved = 0;
  const reasons = new Map();
  for (const line of text.split('\n')) {
    if (line.startsWith('hit ')) { hit++; saved += Number(line.slice(4)) || 0; }
    else if (line.startsWith('miss ')) miss++;
    else if (line.startsWith('uncacheable ')) {
      uncacheable++;
      // `uncacheable <reason> (<secs>)`: the reason is what a slow gate needs to see, so tally it without the timing.
      const reason = line.slice('uncacheable '.length).replace(/ \([\d.]+s\)$/, '');
      reasons.set(reason, (reasons.get(reason) ?? 0) + 1);
    }
    else if (line === 'corrupt') corrupt++;
    else if (line.startsWith('spot ')) {
      spot++;
      if (line === 'spot mismatch') mismatch++;
      // `spot ok <stored_secs> <live_secs>`: the hit above saved nothing.
      const stored = line.startsWith('spot ok ') ? Number(line.split(' ')[2]) : 0;
      if (Number.isFinite(stored)) saved -= stored;
    }
  }
  return { hit, miss, uncacheable, corrupt, spot, mismatch, saved: Math.max(saved, 0), reasons };
}

/** cargo test, with the test binaries run as separate processes in parallel (cargo runs them one after another). */
async function stepCargoTestParallel(oracleEnv = {}) {
  const t0 = Date.now();
  const build = run('cargo', ['test', '--no-run', '--message-format=json'], { cwd: rustDir });
  const exes = [];
  const diagnostics = [];
  for (const line of build.out.split('\n')) {
    if (!line.startsWith('{')) continue;
    let m;
    try { m = JSON.parse(line); } catch { continue; }
    // Keyed by test file: five names exist in both crates (`enchant_plan`, `theory`, ...), so a bare target name
    // would let one binary's timing overwrite the other's and order the queue by the wrong number.
    if (m.reason === 'compiler-artifact' && m.profile?.test && m.executable) {
      const src = m.target?.src_path;
      const name = src ? relative(rustDir, src).split('\\').join('/') : m.target?.name ?? m.executable;
      exes.push({ exe: m.executable, name });
    }
    if (m.reason === 'compiler-message' && m.message?.level === 'error') diagnostics.push(m.message.rendered.split('\n')[0]);
  }
  if (build.status !== 0 || exes.length === 0) {
    return report('cargo test', false, 'build failed', [...diagnostics.slice(0, 6), first(build.out.replace(/^\{.*$/gm, ''), 12)].join('\n'));
  }
  const cores = usableCores();
  // Measured on 16 free cores, warm cache, same workload: a per-BINARY queue at 6 jobs x 3 threads = 224 s, while a
  // per-TEST queue with ~cores workers = 202 s. The binary queue loses because the queue is longest-first and the
  // longest suite stays on one worker for its whole run; its shortest tests then sit behind its longest one. A test is
  // the real unit of work: one process per test, so every worker keeps taking the next test until the queue is empty.
  const workers = Math.max(1, Number(opt('test-jobs', Math.round(cores * 1.2))));
  // `--quick` drops whole heavy suites by full path and says which, so a fast tier is never silently narrower.
  if (flag('quick')) {
    const before = exes.length;
    exes.splice(0, exes.length, ...exes.filter((e) => !QUICK_SKIP.includes(e.name)));
    for (const name of QUICK_SKIP) console.log(`       --quick skips ${name}`);
    console.log(`       --quick: ${exes.length} of ${before} suites run`);
  }
  // `--tests` narrows the run to named targets (a cold/warm proof without the whole suite); the build still
  // compiles every test binary, so this only changes what runs.
  const only = opt('tests', undefined)?.split(',').filter(Boolean);
  if (only && only.length) {
    exes.splice(0, exes.length, ...exes.filter((e) => only.some((name) => e.name.endsWith(`/tests/${name}.rs`))));
  }
  if (exes.length === 0) return report('cargo test', false, 'no test target matched --tests');
  const timings = recordedTimings();
  // One `--list` per binary, then one queue of tests. Every binary's own tests are independent, so this loses nothing.
  const work = [];
  for (const e of exes) {
    const listed = run(e.exe, ['--list'], { env: { ...process.env, ...oracleEnv } });
    const tests = strip(listed.out).split('\n').filter((l) => l.endsWith(': test')).map((l) => l.slice(0, -': test'.length));
    if (listed.status !== 0 || tests.length === 0) return report('cargo test', false, `no tests listed by ${e.name}`, first(listed.out));
    // A binary with no record sorts first: it may be the longest. Otherwise split its recorded seconds evenly (that is
    // the only per-binary number there is); the first recorded run replaces this estimate with real per-test seconds.
    const known = timings[e.name] !== undefined;
    const each = known ? timings[e.name] / tests.length : Infinity;
    for (const test of tests) work.push({ exe: e.exe, name: e.name, test, est: each });
  }
  // Longest first: the last test to start must not be the longest one. Equal estimates keep the build order.
  work.sort((a, b) => b.est - a.est);
  const outputs = [];
  const queue = [...work];
  let done = 0;
  await Promise.all(Array.from({ length: Math.min(workers, queue.length) }, async () => {
    while (queue.length) {
      const w = queue.shift();
      const started = Date.now();
      const r = await new Promise((res) => {
        const c = spawn(w.exe, ['-q', '--exact', w.test], { cwd: join(rustDir, 'dfo-core'), stdio: ['ignore', 'pipe', 'pipe'],
          // Every suite gets the plan: the frozen replay needs `DFO_CORE_ORACLE` unset and a PATH without Node for the
          // dfo-core oracles too, and the live plan sets `DFO_CORE_ORACLE=live`. PATH is kept for the Rust CLI's own
          // children (`sh`, `head`) where the plan installs them.
          env: { ...process.env, ...oracleEnv } });
        let out = '';
        c.stdout.on('data', (d) => { out += d; });
        c.stderr.on('data', (d) => { out += d; });
        c.on('close', (status) => res({ name: w.name, test: w.test, status, out }));
        c.on('error', () => res({ name: w.name, test: w.test, status: 127, out }));
      });
      outputs.push({ ...r, secs: (Date.now() - started) / 1000 });
      done += 1;
    }
  }));
  const slowest = [...outputs].sort((a, b) => b.secs - a.secs);
  if (flag('record-timings')) {
    // Per BINARY seconds (sum of its tests), the unit `recordedTimings()` reads. Only binaries that ran are written, so
    // a `--tests` or `--quick` run never erases the rest; a re-run replaces its own number instead of adding to it.
    const fresh = new Map();
    for (const o of outputs) fresh.set(o.name, (fresh.get(o.name) ?? 0) + o.secs);
    const map = { ...timings };
    for (const [name, secs] of fresh) map[name] = Number(secs.toFixed(1));
    const sorted = Object.fromEntries(Object.entries(map).sort(([a], [b]) => a.localeCompare(b)));
    writeFileSync(join(root, 'tools', 'gate-timings.json'), `${JSON.stringify(sorted, null, 2)}\n`);
  }
  let passed = 0;
  let failed = 0;
  const details = [];
  for (const o of outputs) {
    const s = cargoTestSummary(o.out);
    passed += s.passed;
    failed += s.failed;
    if (o.status !== 0 || s.failed > 0) details.push(`[${o.name} ${o.test}] ${[...s.panics.slice(0, 3), s.panics.length ? '' : first(o.out, 6)].filter(Boolean).join(' | ')}`);
  }
  const ok = details.length === 0;
  console.log(`       slowest: ${slowest.slice(0, 8).map((o) => `${o.test} ${o.secs.toFixed(1)}s`).join(', ')}`);
  return report('cargo test', ok, `${passed} passed, ${failed} failed in ${done} tests over ${exes.length} suites, ${Math.min(workers, work.length)} workers (${((Date.now() - t0) / 1000).toFixed(1)}s)`, details.slice(0, 8).join('\n'));
}

const stop = () => !keepGoing && results.some((r) => !r.ok);

function gateJs() {
  if (!jsPresent()) {
    console.log('no src/ on this branch: the JavaScript gate has nothing to run (use `node tools/gate.mjs rust`)');
    return;
  }
  const env = {};
  if (flag('no-game')) {
    env.HOME = mkdtempSync(join(tmpdir(), 'gate-nohome-'));
    console.log('(js gate without game data: HOME has no launcher config)');
  }
  stepNpmTest(env);
  if (!stop()) stepVendorVerify();
}

/**
 * The JavaScript-tier checks. While `src/save.js` exists these ALWAYS run, in the old order and under the old
 * conditions, whatever the other flags: `--quick`, `--tests` and every live flag (`--live`, `--spot`, `--fresh`,
 * `--no-oracle`, `--real-spells`) go through the same five steps. The only skip is `frozen --check` under
 * `--real-spells`, whose sample is generated from the launcher book and cannot match the committed one. Each step steps
 * aside with a printed reason once `src/` is gone; a live flag with no JavaScript to run it against is a FAILURE, not a
 * pass with no tests.
 */
async function gateJsSteps() {
  const liveFlags = ['live', 'no-oracle', 'fresh', 'spot', 'real-spells'].filter((k) => flag(k) || opt(k) !== undefined);
  const live = liveFlags.length > 0;
  if (!jsPresent()) {
    for (const name of ['rust-data --check', 'oracle --check', 'snapshots --check', 'rust-vectors', 'frozen --check']) {
      report(name, true, 'skipped: no src/ (the JavaScript tier is gone; the committed answers are the only evidence)');
    }
    if (live) {
      // A live tier with no JavaScript to run it against proves nothing: fail rather than pass on skips.
      report('live JavaScript tier', false, `--${liveFlags.join(', --')} needs src/, which is gone; the live tier cannot run`);
      return false;
    }
    return true;
  }
  stepNode('rust-data --check', ['tools/rust-data.mjs', '--check']);
  if (!stop()) stepOracleCheck();
  if (!stop()) stepSnapshotsCheck();
  // Every non-live step runs regardless of `--quick`/`--tests`. The OLD gate ran rust-vectors and frozen --check on
  // every unnarrowed rust run, and only skipped frozen --check under --real-spells (the real tier's sample cannot match
  // the committed one). rust-vectors is still meaningful with --real-spells (it regenerates from the launcher book), so
  // it runs there too. A narrowed run does not narrow these: they do not depend on which test targets run.
  if (!stop()) {
    const vectorsOk = await stepVectors();
    if (vectorsOk && !stop()) {
      if (flag('real-spells')) {
        report('frozen --check', true, 'skipped: the real tier does not match the committed sample');
      } else {
        stepFrozenCheck();
      }
    }
  }
  return !stop();
}

async function gateRust() {
  if (!existsSync(rustDir)) {
    console.log('no rust/ directory on this branch (the port lives on rust-rewrite)');
    results.push({ name: 'rust', ok: false });
    return;
  }
  // The Rust gate lives in `rust/xtask` now: `cargo xtask gate` runs the generated-table lock, the frozen sample and
  // oracle manifests, the snapshot seal and coverage, fmt, clippy, and the suite one process per test with the frozen
  // replay in force. The JavaScript-tier checks above still run here, around it, while `src/` exists.
  for (const v of ['DFO_VECTORS_DIR', 'DFO_FROZEN_DIR', 'DFO_FROZEN_OUT']) delete process.env[v];
  if (flag('no-game')) {
    process.env.XDG_CONFIG_HOME = mkdtempSync(join(tmpdir(), 'gate-noconfig-'));
    delete process.env.DAGGER_USER_DATA;
    console.log('(rust gate without game data: XDG_CONFIG_HOME is empty, DAGGER_USER_DATA unset)');
  }
  // `DFO_REAL_SPELLS` is set globally from `--real-spells` (line ~105) and reaches the tests; the xtask no longer clears it.

  if (!(await gateJsSteps())) return;
  if (stop()) return;

  // The live tier: `DFO_ORACLE`/`DFO_CORE_ORACLE` are the test binaries' switches and the extra flags are the JS oracle
  // cache's. `DFO_ORACLE_SALT` is a fresh UUID per run, exactly as the old gate set it, so a spot check samples different
  // hits each run instead of re-checking the same ones. `cargo xtask gate` keeps an inherited live tier and replays
  // otherwise.
  const env = { ...process.env };
  if (flag('live') || flag('no-oracle')) {
    env.DFO_ORACLE = 'live';
    env.DFO_CORE_ORACLE = 'live';
  } else if (opt('spot') !== undefined || flag('fresh') || flag('real-spells')) {
    env.DFO_ORACLE = flag('fresh') ? 'fresh' : 'use';
    env.DFO_CORE_ORACLE = 'live';
    env.DFO_ORACLE_DIR = opt('oracle-dir', sharedOracleDir());
    env.DFO_ORACLE_SPOT = opt('spot', '0.05');
    env.DFO_ORACLE_SALT = randomUUID();
    env.DFO_ORACLE_STATS = join(env.DFO_ORACLE_DIR, `stats-${process.pid}.txt`);
    rmSync(env.DFO_ORACLE_STATS, { force: true });
    mkdirSync(env.DFO_ORACLE_DIR, { recursive: true });
  } else {
    delete env.DFO_ORACLE;
    delete env.DFO_CORE_ORACLE;
  }
  if (env.DFO_ORACLE !== undefined) {
    console.log(`       the tests run against the live JavaScript (DFO_ORACLE=${env.DFO_ORACLE}, DFO_CORE_ORACLE=${env.DFO_CORE_ORACLE})`);
  }
  const passthrough = [];
  for (const k of ['quick', 'full', 'keep-going', 'no-game', 'record-timings']) if (flag(k)) passthrough.push(`--${k}`);
  for (const k of ['test-jobs', 'lines']) if (opt(k) !== undefined) passthrough.push(`--${k}`, opt(k));
  if (opt('tests', undefined) !== undefined) passthrough.push('--tests', opt('tests'));
  const r = run('cargo', ['run', '--quiet', '--package', 'xtask', '--', 'gate', ...passthrough], { cwd: rustDir, env });
  const text = strip(r.out);
  const steps = text.split('\n').filter((l) => /^\[( ok |FAIL)\] |^GATE |^       /.test(l));
  for (const line of steps) console.log(line);
  const passed = r.status === 0 && text.includes('GATE PASSED');
  report('cargo xtask gate', passed, passed ? 'passed' : `exit ${r.status}`, passed ? '' : first(r.out));
}
function gateMutate() {
  const file = argv[1];
  if (!file || file.startsWith('--')) {
    console.error('usage: node tools/gate.mjs mutate <file under rust/dfo-core/src> --tests a,b [--count N] [--seed S] [--lines a-b] [--jobs J] [--max-mem SIZE]');
    process.exit(2);
  }
  // The sweep lives in `cargo xtask mutate` now. The gate clears the tier variables and forwards the flags it shares.
  for (const v of ['DFO_VECTORS_DIR', 'DFO_FROZEN_DIR', 'DFO_FROZEN_OUT']) delete process.env[v];
  // Every flag this wrapper does not forward is refused by name: `--no-mem-cap` (there is no uncapped mode) and `--full`
  // (the full tier is `DFO_VECTORS_DIR`) fail loudly.
  for (const gone of ['no-mem-cap', 'full']) {
    if (flag(gone)) {
      report(`mutate ${file}`, false, `refused: --${gone} is gone; set DFO_VECTORS_DIR for the full tier, use --max-mem/--jobs for the cap`, '');
      return;
    }
  }
  const known = new Set(['tests', 'count', 'seed', 'timeout', 'jobs', 'max-mem', 'lines']);
  const unknown = argv.slice(2).filter((a) => a.startsWith('--')).map((a) => a.slice(2)).filter((a) => !known.has(a));
  if (unknown.length) {
    report(`mutate ${file}`, false, `refused: unknown option(s) --${[...new Set(unknown)].join(', --')}`, '');
    return;
  }
  const passthrough = ['tests', 'count', 'seed', 'timeout', 'jobs', 'max-mem', 'lines'].flatMap((k) => {
    const v = opt(k, undefined);
    return v === undefined ? [] : [`--${k}`, v];
  });
  const r = run('cargo', ['run', '--quiet', '--package', 'xtask', '--', 'mutate', file, ...passthrough], { cwd: rustDir });
  const text = strip(r.out);
  const summary = text.split('\n').find((l) => new RegExp(`^${file.replace('.', '\\.')}:`).test(l)) ?? first(r.out, 6);
  const survivors = text.split('\n').filter((l) => /^\s+SURVIVOR /.test(l) || /^\s{6}\S/.test(l)).join('\n');
  const survived = Number((summary.match(/(\d+) survived/) ?? [])[1] ?? NaN);
  const ok = r.status === 0 && survived === 0;
  // A survivor is not an error by itself (it may be an equivalent mutant) but it must be looked at: report it as FAIL
  // so an agent cannot call a stage done with an unread list.
  report(`mutate ${file}`, ok, summary.trim(), survivors || first(r.out));
}

async function gateFreeze() {
  // While the JavaScript exists this regenerates the sample into a scratch directory and proves it byte-identical; once
  // it is gone only the manifest recompute survives, and the run says so instead of calling a dead command.
  for (const v of ['DFO_VECTORS_DIR', 'DFO_FROZEN_DIR', 'DFO_FROZEN_OUT']) delete process.env[v];
  if (flag('write')) {
    if (!jsPresent()) {
      report('frozen write', false, 'refused: --write regenerates the sample from the JS generators, which are gone; use `cargo xtask frozen --update --reason ID`', '');
      return;
    }
    if (!stepFrozenVerify()) return;
    if (!(await stepVectors())) return;
    if (!stepNode('frozen write', ['tools/vector-freeze.mjs'], 'sample written')) return;
    stepFrozenAudit();
    return;
  }
  if (!jsPresent()) {
    const r = run('cargo', ['run', '--quiet', '--package', 'xtask', '--', 'frozen'], { cwd: rustDir });
    const ok = r.status === 0;
    report('cargo xtask frozen', ok, ok ? strip(r.out).trim() : `exit ${r.status}`, ok ? '' : first(r.out));
    console.log('       the generators are gone: a sample change is `cargo xtask frozen --update --reason ID` (see rust/tests/frozen/README.md)');
    return;
  }
  if (!stepFrozenVerify()) return;
  if (await stepVectors()) {
    stepFrozenReproduce();
    stepFrozenCheck();
  }
}

function gateIsolated() {
  const passthrough = argv.slice(1).filter((a) => a !== 'isolated');
  const r = run(process.execPath, ['tools/js-isolation-check.mjs', ...passthrough], { timeout: 0 });
  const ok = r.status === 0;
  const line = strip(r.out).split('\n').filter((l) => /^js-isolation:/.test(l)).pop() ?? '';
  return report('js isolation', ok, ok ? `${line.replace(/^js-isolation: /, '')} (${r.secs}s)` : `exit ${r.status}`, first(r.out));
}

/** The three dfo-core JS oracles (`rust/tests/{planner,probe,sidebar}_oracle.mjs`): their committed answers must be what
 *  the live JS still prints, so the frozen differential cannot drift while `src/` and `vendor/` exist. `--write` records
 *  them again (an intended JS change), `--check` (the default) writes nothing and fails on a difference. */
function gateOracle() {
  const args = ['tools/oracle-freeze.mjs'];
  if (!flag('write')) args.push('--check');
  stepNode(flag('write') ? 'oracle write' : 'oracle --check', args, flag('write') ? 'frozen oracle answers written' : 'frozen answers match the live JS');
}

/** The freeze tool's own audit: every hand-written case kept, every witnessed branch value covered, the size in band. */
function stepFrozenAudit() {
  return stepNode('frozen audit', ['tools/vector-freeze.mjs', '--audit'], 'sample audit passed');
}

// ---- main -------------------------------------------------------------------------------------------------------
const cmd = argv[0];
if (!cmd || cmd === '--help' || cmd === '-h') {
  console.log(HELP);
  process.exit(cmd ? 0 : 2);
}
if (cmd === 'js') gateJs();
else if (cmd === 'rust') await gateRust();
else if (cmd === 'freeze') await gateFreeze();
else if (cmd === 'oracle') gateOracle();
else if (cmd === 'isolated') gateIsolated();
else if (cmd === 'all') {
  gateJs();
  if (!stop() && existsSync(rustDir)) await gateRust();
} else if (cmd === 'mutate') gateMutate();
else {
  console.error(`unknown gate "${cmd}"\n${HELP}`);
  process.exit(2);
}

const failed = results.filter((r) => !r.ok);
console.log(failed.length ? `\nGATE FAILED: ${failed.map((r) => r.name).join(', ')}` : '\nGATE PASSED');
process.exit(failed.length ? 1 : 0);

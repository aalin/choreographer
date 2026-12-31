# 4. Worktrees and build output

Tested on 2026-12-28 with Cargo 1.93.0 on macOS (Apple silicon, APFS).

## Decision

- Keep a fixed pool of worktree slots, each with its own build output.
- Fill a new slot by cloning directories such as `target` with APFS copy-on-write.
- **Clone first, then check out the files:** `git worktree add --no-checkout`, clone, `git reset --hard`.
- **Never share one Cargo build directory between worktrees.**

## Why not a shared build directory

Cargo decides what to rebuild from modification times, and it treated the same package in two worktrees as one. The second worktree then ran the first one's program:

| Situation | Result |
|---|---|
| Shared build directory, second worktree with different code | **runs the other worktree's code** |
| `target` cloned after the files were checked out | **runs the code from the clone's source** |
| `target` cloned before the files were checked out | correct |
| Switching branch in an existing slot | correct |

Nothing warns about this, so a worker's tests could pass against code it did not write. Builds in a shared directory also had to wait for each other's lock.

Repeat it with `spikes/stale-builds <empty-dir>`.

## Cost of a slot

Measured on a 24,000-line project with 228 compiled crates and 1.1 GB of build output, using Cargo's default settings:

| Step | Time | Extra disk |
|---|---|---|
| Cold build | 221 s | 1,140 MB |
| Clone `target` into a new slot | 1.7 s | about 0 MB |
| First build in that slot | 22 s | 342 MB |
| Build after switching branch in the slot | 4 s | 69 MB |

So a cloned slot cost about a third of the space of a separate cold build, and later branches cost little. The first build in a slot recompiles the project's own crate, but no dependencies.

Repeat it with `spikes/measure-worktrees share <rust-repository> <dir>`. These are single runs on a computer in normal use, so treat the times as approximate.

## Effect of build settings

Build output of a smaller project (70 packages):

| Settings | Size |
|---|---|
| Cargo's defaults | 223 MB |
| Line tables only, no debug info for dependencies | 154 MB (31% less) |
| The same, without incremental compilation | 128 MB (43% less) |

These settings belong to each project. Choreographer should let `choreographer.toml` set environment variables for workers, such as `CARGO_INCREMENTAL=0`, and not change a project's build by itself.

## Other findings

- **`node_modules` works too.** A clone of 162 MB took 1 s, and `npm run build` (TypeScript and Vite) succeeded in the new location. Tools that store absolute paths may still need a setup command.
- Build output grows with every new variant of a crate, see below. How large it becomes over many assignments was not measured. The size limit for a slot covers this.

## Why build output of this repository grew, and what was changed

Tested on 2026-12-30. One worktree had reached 6.3 GB in a day, with 12 variants of the test program of `choreographer-tui`.

**Cause:** Cargo turns on the features that the selected packages need together, also in crates of others (`syn`, `libc`, `once_cell`, `thiserror`). `--workspace`, `-p choreographer` and `-p choreographer-tui` selected different ones, so each built its own variant of nearly all our crates. Every change of a dependency or its features then adds a new set of variants, and Cargo never deletes the old ones. The lock file or a manifest changed in 25 commits within four days.

**Change:** commands for one crate also select `-p choreographer`, which depends on all others. Its dev-dependencies turn on `typescript` in the core, as those of `choreographer-web` do, so it selects the same features as `--workspace`. A feature that only the dev-dependencies of another crate turn on has to be added there too. The installed program does not contain `ts-rs`, because dev-dependencies are not part of it.

| Size of a fresh `target` | Before | After |
|---|---|---|
| Build and Clippy of `bin/check` | 1,285 MB | 1,294 MB |
| Then a TUI test, an integration test, Clippy for the TUI, `bin/build-web`, `bin/try-tui` | 2,027 MB | 1,294 MB |
| Added by the same commands after one more feature of `rustix` | 1,182 MB | 550 MB |
| One TUI test after a changed line, median of 5 | 19 s (13 to 30) | 25 s (18 to 30) |

Other agents were building, so times vary widely. Both commands for the TUI test compile exactly one unit, the test program, so the difference is not caused by the change. Tests and Clippy still have separate builds.

**Debug info of our own crates**, for `cargo test --workspace --no-run`, single runs. Measured before the change below:

| Setting | Size | `.rcgu.o` | Clean build | After a changed line in the core | Backtrace of a failing test |
|---|---|---|---|---|---|
| `line-tables-only` (before) | 1,199 MB | 241 MB | 128 s, CPU 489 s | 220 s, CPU 196 s | functions and lines |
| `debug = false` | 815 MB | 0 | 87 s, CPU 397 s | 33 s, CPU 127 s | functions |
| `split-debuginfo = "packed"` | 1,164 MB | 0, but 261 MB of dSYM | 143 s, CPU 412 s | 51 s, CPU 191 s | functions and lines |
| `split-debuginfo = "off"` | 892 MB | 0 | 108 s, CPU 478 s | 65 s, CPU 174 s | functions, no lines for our crates |

Compare the CPU times, because the load changed between runs. The message of a panic names its file and line with every setting.

**Decision (2026-12-30): `debug = false` for the dev profile.** It saves 384 MB of build output and about a third of the CPU time of a change in the core. The disadvantage is accepted: the backtrace of a failing test names the functions but not their lines. The panic message still has file and line. For one run with lines, use `CARGO_PROFILE_DEV_DEBUG=line-tables-only cargo test ...`.

## Baseline for this repository

Clean build 11.5 s, rebuild after a change in the core crate 1.6 s, `target` 34 MB, with 4 crates and only `clap` as a dependency.

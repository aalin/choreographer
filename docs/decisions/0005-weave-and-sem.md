# 5. weave for merges, sem for showing changes

Tested on 2026-12-29 with weave 0.7.1, sem 0.30.1 and git on macOS (Apple silicon), on this repository.

## Decision

- **weave: do not use it**, neither as a merge driver nor as a second attempt after git found a conflict. It solved 4 of 34 real conflicts, and one of these 4 results did not compile. As a driver it also hides changes of one side in `workers.rs`.
- **sem: do not use it**, neither for the review in the TUI, nor for reviewing agents, nor for the planner. Its list is complete, but it reports functions as moved that did not move, and it adds to the diff instead of replacing it.

Look at weave again if it merges files that contain conflict markers as text, and no longer turns clean merges into conflicts.

## weave: numbers

Real conflicts are work that went back to its worker. Pairs are two versions of different tasks that were never merged like this. The two kinds are counted separately.

| | Real conflicts | Pairs |
|---|---|---|
| Merges with a conflict in git | 34 | 130 |
| Of these, solved completely by weave | **4** (12%) | 9 (7%) |
| Files with a conflict, git | 81 | 433 |
| Of these, solved by weave | 18 | 92 |
| Files that only conflict with weave | **13** | **65** |
| Files with a conflict, weave | 76 | 406 |

Merges that git does cleanly also got worse. weave reported a conflict in 14 of 70 such pairs, and in 3 of 6 real merges where only `bin/check` had failed. Over all merges, both sides had changed 1222 files that git merges cleanly, and weave reported a conflict in 102 of them, 59 times in `workers.rs`.

The files that conflict most, in the real cases:

| File | Conflicts in git | Solved by weave |
|---|---|---|
| `app.rs` (TUI) | 11 | 1 |
| `view.rs` (TUI) | 9 | 3 |
| `README.md` | 8 | 0 |
| `protocol.rs` | 6 | 1 |

weave mostly solves neighbouring `use` and `mod` lines and neighbouring new functions. Most merges also have a conflict of another kind, so the work goes back anyway.

### The four that it solved

| Task | `cargo check` | Compared with the merged work |
|---|---|---|
| 91 | passes | identical |
| 59 | passes | The worker also corrected a text and added tests, because the merged work had added a new state. |
| 65 | passes | The worker also changed how locks are released. |
| 112 | **fails** | The worker also had to handle two new kinds of edits in `history.rs`, a file without a conflict. |

A conflict in a `use` line was often the sign that two changes belong together. Without it, only `bin/check` would have noticed task 112, and nothing would have noticed the wrong text of task 59.

Of the 9 solved pairs, one gives the result of task 91 again, and one the failure of task 112. The other seven compile, but one of them fails `cargo fmt --check`, because weave does not sort `use` lines. `bin/check` would send such work back.

## Does weave merge something wrongly without reporting it?

**Yes, once.** In a pair of tasks 87 and 79, git merges `app.rs` cleanly. weave also reported success, but added three empty imports such as `use choreographer_core::protocol::{ };`. Clippy rejects them. No code was lost.

We counted the lines of every file that both sides had changed and weave called clean, and read what did not add up. That finds lost and doubled lines, but not a wrong order. The files that weave solved in real conflicts were also compared with the work of the worker, and the merge itself was right in all 18. Like git, weave says nothing if both sides raise `PROTOCOL` to the same number, as in task 8.

**Worse is a conflict that cannot be seen.** `workers.rs` contains `<<<<<<<` in the text of its tests. weave then gives up on the file if both sides changed it: it reports a conflict, but leaves our version without any markers. Up to 165 lines of the other side were missing. A worker who looks for markers finds none and would drop these changes. With the text renamed, the same merge was clean.

## weave: other findings

- **It works with all our ways to merge:** `git merge-tree --write-tree`, `cherry-pick` and `merge`. The first two gave identical files.
- **Time:** 0.6 to 2.7 s for a merge, instead of 0.03 to 0.05 s with git alone.
- **Conflicts are not smaller:** where both report one, they have 1154 lines instead of 1030 in the real cases. New ones can be huge, up to 4,200 lines and once 6,800 in `app.rs`.
- **If it crashes** (a signal, or an exit code above 128), git stops with "failure to merge". `apply` would return an error, and the work could not be merged at all.
- **If it is not installed** but configured, git reports a conflict in every file that both sides changed, without markers.
- **Markdown:** new sections at the same place are merged, new items in the same list are not. That is why `README.md` never got better.
- **TOML:** new keys in the same table are merged.
- **Network:** it needs none. It ran in a sandbox without access. License: MIT or Apache 2.0. The driver has 69 MB.

## sem: numbers

Characters of the diff, and of the list of changed functions and types:

| Task | Files | Diff | sem, plain | sem, JSON | Wrongly "moved" |
|---|---|---|---|---|---|
| 104, only `AGENTS.md` | 1 | 9,661 | 471 | 14,156 | 0 |
| 112, small | 10 | 33,348 | 3,188 | 183,593 | 14 of 81 |
| 90, mostly tests | 14 | 55,230 | 5,701 | 355,565 | 1 of 112 |
| 87, medium | 24 | 83,491 | 6,173 | 643,119 | 5 of 140 |
| 8, large | 42 | 182,475 | 10,690 | 1,347,594 | 13 of 272 |
| 61, large | 35 | 211,797 | 14,358 | 1,350,911 | 14 of 383 |

- **Complete:** every changed file is listed, and all but 2 of 5,725 added lines are in a listed entry.
- **Partly wrong:** methods in an `impl` count as moved if lines were added above it, because sem names the block by its line, as in `moved from Tui@L306`. The last column counts those whose text is the same and that stayed in their file. Task 8 also shows `impl Graph` and `check` as deleted and added.
- **Noisy:** about every fifth entry of task 8 is `orphan module-level`, which only means "something outside of functions".
- **Little is said:** names have no type in front, so a list has several `new` and `update`. In task 87, 15 functions of `workers.rs` are listed as modified only because a helper got one more argument.
- It takes 0.1 to 1.3 s. License: MIT or Apache 2.0.
- **Network:** it can upload diffs to a cloud service, according to its help only after consent. It counts its use in `~/.sem/stats.json`, although `SEM_NO_TELEMETRY=1` was set. Nothing needed the network.

## sem: who would it help?

- **The user's review: a little, but not with sem.** A list of changed functions to jump to would help with 42 files. In task 87 it shows at once that `config.rs` got `LastValid` and `ProjectConfigs`. But false moves cost trust in a review. `choreographer-syntax` already parses the code of reviews with tree-sitter, so a list of our own would need no program of 90 MB that users have to install.
- **Reviewing agents: no.** They need the whole diff anyway, so the list only adds 5 to 10% to it. They can read all files of the project. The JSON is 1.5 to 8 times as long as the diff.
- **The planner: no.** It plans before the code exists, with paths and not with functions. Afterwards the summary of the worker says what changed and why. For task 112, sem lists 17 times `module-level`, but not what the change is for.

## How to repeat it

1. Download `weave-cli`, `weave-driver` and `sem` from the releases of `Ataraxy-Labs/weave` and `Ataraxy-Labs/sem` into an empty directory, and compare the checksums.
2. Make two clones with `git clone --shared --no-checkout`, so that they also see commits without a branch. Run `weave setup --local` in one. It changes only this clone.
3. Search `daemon.log` for `Does not fit the merged work`. For each entry, take the last commit with the title of the task before that time (`git fsck --unreachable --no-reflogs`), and the commit of `choreographer/integration` with which `git merge-tree` reports the files of the log.
4. Run `git merge-tree --write-tree --name-only --no-messages <integrated> <commit>` in both clones, and compare the trees with each other and with the commit that was merged in the end.
5. Check clean trees with `cargo fmt --all --check` and `cargo check --workspace --all-targets`, in one build directory.
6. For sem: `sem diff --from <commit>^ --to <commit> --format plain`, and `git diff <commit>^ <commit>`.

## What remains unknown

- **Few cases:** 34 real conflicts of one project in two days, and only 4 clean results. Several are attempts of the same task. The pairs repeat the same changes even more, so their 130 merges are not independent.
- **Early conflicts are less certain.** The log named the files only later, so 11 of the 34 were matched by time alone. Four older entries of the log could not be found at all, nor could one of the later ones and two repeated ones.
- Only `cargo check` and the format were checked, not the tests or Clippy. The computer was busy, so times are approximate.
- Other languages may do better. This repository is nearly all Rust and Markdown.
- We did not compare with mergiraf, a similar tool.

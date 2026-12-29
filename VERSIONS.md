# Versions

## Unreleased

- **Saving a SQLite registry waits for another writer instead of failing.**
  `save_registry` read `registry_entries` before it wrote, in a transaction that
  took the write lock only at the first write. When another process wrote in
  between, SQLite refused the save at once with `database is locked`, and the
  30-second busy timeout did not apply. The save now takes the write lock before
  it reads.
- **A held registry lock names its holder while other locks churn.**
  The kernel rebuilds `/proc/locks` for each `read(2)`, so an unrelated lock
  released in the middle of a pass could make that pass skip the held lock, and
  `RegistryLockWaitExceeded` reported `unknown (no /proc/locks entry)`. When a
  pass shows no holder, the file is now read again up to 10 times, 1 ms apart.
  A pass that shows the holder is still the only read.

## 0.3.24 (2026-11-06)

- **The Release workflow can create the GitHub Release (`#tmuxrouterreleaseperms`).** The publish job grants `contents: write`, so Create GitHub Release is not rejected with HTTP 403 on a tag that contains this workflow.

## 0.3.23 (2026-11-05)

- **Every `RegistryLock` acquisition waits a bounded, named time (`#tmuxrouterboundedlock`).**
  `RegistryLock::acquire` blocked in `flock` with no limit, and so did the
  acquisitions tmux-router takes itself (`with_registry`, `with_registry_val`,
  `update_window_for_entry`, `prune`). A caller queued behind a holder that
  never let go hung silently. Acquisition now polls a non-blocking lock on the
  guard's own file descriptor until it succeeds or the bound passes, so the
  attempt that succeeds is the acquisition (no free-to-taken gap a probe-then-
  lock wrapper had), and gives up with a typed `RegistryLockWaitExceeded` that
  names the lock file, the purpose, the time waited and the holder's pid and
  command line (`/proc/locks` on Linux). New API: `RegistryLock::acquire_for`
  (named purpose), `RegistryLock::acquire_with` (explicit `RegistryLockWait`
  bound + heartbeat called about once a second while waiting),
  `set_registry_lock_wait` / `registry_lock_wait` (process-wide policy used by
  `acquire` and every internal acquisition; default 30s, no heartbeat),
  `registry_lock_file_path`, `registry_lock_acquisitions_on_this_thread`,
  `registry_lock_held_on_this_thread`, `flock_holder_pids`. The lock lives in
  the new `registry_lock` module and is re-exported from `registry` and the
  crate root.

- **A selection effect never activates a `stash` window (`#stashfocuswindow`).**
  `Tmux::select_pane` batches `select-window -t <pane>` with `select-pane`, and
  tmux resolves that target to whatever window the pane lives in *now*. A focus
  pane still parked in the stash therefore dragged the client into the stash
  window — the reported "navigating to a document focuses the tmux stash
  window". Neither a recorded window id (which still names the visible window)
  nor a live one (which points straight at the stash) can decide this; stash
  *membership* is the predicate. The reconcile SELECT step and the phase-6
  focus reselect now degrade to `select_pane_preserving_window` for a stashed
  pane, leaving surfacing to the structural reconcile's swap/attach.
  `restore_operator_focus` already applied this rule; these were the remaining
  selection sites.

## 0.3.20 (2026-07-29)

- **Controller-proven pane bindings bypass document resolution.** A live
  `pre_resolved_panes` entry now resolves before filesystem existence checks,
  editor-authority callbacks, and registry lookup. This supports unsaved
  editor buffers and removes redundant authority RPCs from tab-navigation
  reconciliation.
- **Passive reconciliation defers redundant global diagnostics.** Full tmux-tree
  scans remain on deliberate/manual syncs, while passive editor ingress uses
  the reconcile and focus-invariant diagnostics already produced by its effect.

## 0.3.19 (2026-07-29)

- **Passive reconciliation preserves the active pane as well as its window.**
  When the requested document pane is adjacent in the visible window, the
  router skips selection instead of briefly diverting keyboard input. Background
  windows may still update their internal selected pane without activation.
- **Passive focus invariants emit actionable runtime diagnostics.** Every
  background selection compares the client-visible window and pane before and
  after the effect. Unexpected movement logs a structured
  `focus_steal_detected=true` warning with the boundary, target, and snapshots,
  then immediately restores the operator pane.

## 0.3.18 (2026-07-29)

- **Passive layout reconciliation is client-window neutral throughout.** Pane
  selection inside a background destination window no longer runs the
  `select-window` half of the normal focus operation. This removes the transient
  `working → stash → working` focus flash that final-state checks could not
  detect, while explicit focus actions still activate their requested window.

## 0.3.17 (2026-07-29)

- **Passive stash moves preserve the stash window's selected pane.** Moving an
  unrelated pane into a detached stash window no longer changes which session
  appears selected inside that window. The router snapshots and restores the
  destination's internal selection without activating the window.

## 0.3.16 (2026-07-28)

- **Caller-proven pane bindings outrank spare layout geometry.** `SyncOptions`
  accepts ephemeral file-to-pane bindings that an owning controller has already
  proven. Live bindings resolve before the local registry and cannot be aliased
  to an unrelated visible spare; dead bindings safely fall back to normal
  resolution. This lets parent workspaces surface nested-project actors without
  copying the nested project's durable registry state.

## 0.3.12 (2026-06-27)

- **Stash-origin pane replacement avoids `swap-pane`.** A 1-in/1-out reconcile still uses the atomic `swap-pane` fast path for ordinary panes, but if the incoming pane is parked in a `stash`/`stash-*` window it now skips `swap-pane` and reattaches through ATTACH/DETACH. This avoids the tmux crash path reported when panes move from the stash window back into the visible agent-doc window.
- **`break_pane` no longer calls tmux `break-pane`.** `Tmux::break_pane()` now emulates the move with a detached temporary window, `join-pane`, and placeholder cleanup. This avoids tmux 3.7 server exits while preserving the same-session new-window behavior callers expect.
- **Default submit uses named Enter again.** `Tmux::send_keys()` now keeps the one-process submit boundary but types the payload with `send-keys -l` and submits with a separate named `Enter` tmux command in the same invocation. The default helper no longer sends a hex payload ending in carriage return; the Kitty Return helper remains the explicit enhanced-keyboard fallback.
- **Standalone CI no longer requires sibling dev checkouts.** Removed unused `existence` and `module-harness` dev-dependencies so `cargo clippy` and `cargo test` work in the standalone `tmux-router` repository checkout used by GitHub Actions.
- **Protected outgoing on a 1-in/1-out reconcile preserves layout (`#jb-nav-3pane-promote-swap`).** When the SWAP fast path detects exactly one pane to attach and one to detach but the outgoing pane is protected (busy / `protect_pane`), `reconcile` no longer falls through to ATTACH-the-incoming while DETACH skips the busy outgoing pane — that grew the window to N+1 panes (the "3 panes for a 2-column editor" navigation regression). It now preserves the current layout, leaves the incoming pane stashed, and defers so the caller's retry resurfaces it once the pane frees.
- **OpenCode submit can use Kitty keyboard Return.** `Tmux::send_keys_with_kitty_return()` sends one tmux hex-byte payload ending in the Kitty keyboard `Return` sequence. This lets OpenCode callers avoid panes that interpret bare tmux carriage return as newline input.
- **RegistryEntry docs/tests now lock the current supervisor fields.** The API
  and registry docs now list `session_id` and `supervisor_instance_id`, and
  registry tests cover both modern round-trip serialization and legacy JSON
  defaults. This makes editor diagnostics that claim those fields are missing
  easier to classify as stale flycheck or wrong-checkout state.
- **Literal submit writes now stay in one tmux invocation for managed TUI panes.** `Tmux::send_keys()` no longer shells out twice for literal text and a later `Enter` keypress. The submit boundary stays in one tmux process invocation so managed panes do not see a cross-process timing gap. Added a regression that locks the command shape.
- **Callers can now block ephemeral donor/spare-pane assignment for specific unresolved files.** `SyncOptions` now exposes an `allow_unresolved_pane_assignment` callback, and `sync` skips both same-column donor reuse and target-window spare-pane reuse when the caller rejects a file. This lets higher-level tools fail closed for managed-but-unresolved documents instead of silently aliasing another live pane into that column. Added a regression that blocks spare-pane reuse for a missing left-column file.
- **Session/key primitives extracted from agent-doc.** `Tmux` now owns `send_key()` and `ensure_pane_in_session()`, so sibling projects can reuse single-key dispatch and fail-closed session checks without shelling out for their own wrappers.

- **Pane-local `remain-on-exit` now survives stash/rescue moves.** `Tmux::enable_remain_on_exit()` now sets the option at pane scope (`set-option -p -t <pane>`) instead of on the original window, so a pane moved with `join-pane` into a stash window still remains inspectable if its process exits later. Added a regression test that stashes a pane first, then exits it, and proves tmux retains the dead pane plus its exit status.

## 0.3.9 (2026-04-04)

- **Cross-session pane operations**: `SessionScope::join_pane` and `SessionScope::swap_pane` now allow cross-session moves (with log warning) instead of blocking them. Registered panes drift between sessions during stash/rescue cycles; blocking left orphaned panes that could never return.
- **Last-pane guard**: Never stash the last pane in a window. Previously the stash loop could remove all panes, causing tmux to close the window entirely.
- **`--window` is authoritative for target session**: When `--window` is provided, its session takes priority over wanted panes' session. Wanted panes may have drifted to other sessions during stash/rescue; `--window` represents the user's intent.

## 0.3.8 (2026-04-01)

- **Stash guard for unresolved managed files**: When all pane columns are empty because managed files failed to resolve (dead panes, pruned registry), skip stashing to preserve existing layout. Only stash when files are truly unmanaged (no session UUIDs).

## 0.3.7 (2026-03-31)

- **SyncOptions.protect_pane**: Add callback for busy pane guard — protected panes are skipped during stash operations.

## 0.3.6 (2026-03-29)

- **No early exits**: Removed all early exits from `sync` — the full reconcile path now runs for 0, 1, or 2+ resolved panes uniformly. Previous early exits for `resolved < 2` bypassed the DETACH phase, leaving orphaned panes from previous layouts visible.
- Reconcile detail file logging to `/tmp/agent-doc-sync.log`
- Empty pane_columns bail stashes all panes via `--window`
- Test: `test_sync_single_resolved_stashes_excess` verifies 1-pane reconcile stashes excess

## 0.3.5 (2026-03-29)

- Sync trace logging at key decision points (resolution summary, exit path, full reconcile entry)
- Early-exit stash removed: preserves previous-column panes instead of stashing
- Test updated: `test_sync_early_exit_preserves_other_panes`

## 0.3.4 (2026-03-29)

- Early-exit stash now derives session from pane via `pane_session()` instead of `doc_tmux_session` (was always None = dead code)
- New test: `test_sync_early_exit_stash_derives_session_from_pane`

## 0.3.3 (2026-03-30)

- **Integration test**: Add test for early-exit excess pane stashing
- **Docs**: Update README for early-exit stash behavior

## 0.3.2 (2026-03-28)

- **alive_pane_ids**: Bulk method for O(1) pane liveness checks
- **Clippy fixes**: v0.3.1 cleanup

## 0.3.0 (2026-03-25)

- **kill_pane safety guards**: Cross-session check, prevent killing panes outside managed sessions
- **Stash orphan fix**: `stash_pane` kills pane on join failure instead of creating orphan window

## 0.2.9 (2026-03-24)

- **swap_pane**: Atomic 1:1 pane replacement via `swap-pane`
- **Focus-steal logging**: Diagnosis logging during detach/stash operations

## 0.2.8 (2026-03-18)

- **Numeric session fix**: Fix session name ambiguity in `new_window()` for numeric session names

## 0.2.7 (2026-03-18)

- **TmuxBatch**: Fire-and-forget command batching

## 0.2.6 (2026-03-17)

- **split_window**: Add `split_window` method to Tmux

## 0.2.5 (2026-03-17)

- Improve `send_keys` timing (50ms → 100ms delay) and add session logging to `focus_pane`
- Fix `first_pane_join_flag()` for layout-correct initial join

## 0.2.4 (2026-03-09)

- Assign spare window panes to unresolved files (Phase 1.75)

## 0.2.3 (2026-03-09)

- Add `file_panes` to `SyncResult`

## 0.2.2 (2026-03-07)

- Nested lock detection, `acquire_or_skip`, race condition tests

## 0.2.1 (2026-03-07)

- Add advisory file locking (flock) for registry safety

## 0.2.0 (2026-03-06)

- Add CLI binary with `send`, `capture`, and file-name addressing

## 0.1.3 (2026-03-06)

- Fix stash window creation with numeric session names

## 0.1.2 (2026-03-05)

- Fix: resize stash window before join to prevent "pane too small" errors

## 0.1.1 (2026-03-04)

- Add `prune()` function for registry cleanup

## 0.1.0 (2026-03-04)

- Initial extraction from agent-doc
- SyncResult, GitHub Actions CI/release, mdbook docs

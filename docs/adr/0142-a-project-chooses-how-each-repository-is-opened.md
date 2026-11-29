# 0142. A project chooses how each repository is opened

Status: accepted, 2026-11-29. Extends ADR-0141. Source: the owner, 2026-11-29, "in projects, add an option to use a
worktree or not; today it always uses a worktree, which is very annoying". Built narrower than first proposed
(2026-11-27): two policies, worktree and in place; a worktree of a local checkout waits for a need.

## Context

A project's repositories were strings: a forge remote, or an absolute folder path (ADR-0141). Every string was parsed
again where it was used, and the mode followed from the kind of string: a remote always opened as a worktree of Remit's
clone, a path in place. Four of the owner's five projects named a remote, so every chain got a worktree. Even the one
project that named a folder had chains open the repository's remote as a worktree, because a Chair that named the
repository rather than the folder got the forge path.

## Options

1. **A project-wide switch.** One flag per project. A project with a shared remote and a personal checkout would have to
   give both the same policy, and the flag says nothing of where in-place work happens.
2. **Keep strings, document that the path is the switch.** No migration. The page and the Chair's brief would each parse
   the string again to say which mode applies, and a third mode could not be written.
3. **A typed policy per repository (chosen).** `model::ProjectRepo` is `worktree { remote }` or `in_place { path }`,
   parsed and normalized once when the Assistant writes the project.

## Decision

Option 3.

| Policy | Where agents edit | Where approval records the result |
| --- | --- | --- |
| `worktree` | A chain worktree from Remit's clone, on a branch of its own | The forge base, through the repository's merge queue |
| `in_place` | The folder itself on the Remit server, one chain at a time | The folder's checkpoint, with a commit on its current branch when it is Git; nothing is pushed |

- The owner tells the Assistant. `create_project` and `update_project` take `repos: [{kind, remote | path}]`, the same
  shape `read_project` shows, so the Assistant writes a project back whole. `crew::project::checked_repo` normalizes a
  remote to `host/group/project` and a path to its absolute form with `~/` expanded.
- The owner's choice holds however the Chair names the repository. `open_repo` reads each in-place folder's checkout
  origin and opens the folder when the Chair names that remote, its path, its short name or the folder's own name
  (`shipping::repo::in_place_named`). Only then does a short name resolve among the worktree remotes.
- The Chair's brief lists each repository with its policy. The Projects page shows it beside the name, with "tell the
  Assistant to change it".
- Migration 0133 turns each stored string into the policy it meant: a path in place, a remote as a worktree.

## Consequences

- In-place work runs one chain at a time per folder: `open_folder` refuses a second chain until the first is done. That
  is the price of no worktree, and the brief and the tool say it.
- An in-place Git checkout gets commits on its current branch. Remit does not push them; the owner, or his own tooling,
  does.
- Opening and landing read the chain's `RepoWork`, so a later project edit does not redirect work already open.

## Revisit when

- The owner wants isolation from a local checkout rather than Remit's clone: add a `local_worktree { path }` policy (a
  worktree from the checkout's committed HEAD, its approved result on the chain's branch there).
- Installations need directory authorization: enforce it at `open_folder`'s eligibility check, which every in-place
  open passes.

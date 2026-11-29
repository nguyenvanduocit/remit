# 0144. The project in focus narrows every view, and the server keeps it

Status: accepted, 2026-11-29. Amends ADR-0108, point 7 (the board and Objectives narrowed by `?project=<id>`). Source: the
owner, 2026-11-29, "support global project persistent filter".

## Context

ADR-0108 narrowed the board, the column beside an open chain and the Objectives tab to one project with `?project=<id>`,
view state in the address. Each of those views had its own filter control. A move to another page dropped the parameter, a
fresh visit to `/` started on every project, and a second tab or channel knew nothing of it. An owner working on one
product picked it again on almost every page.

## Options

1. **Carry `?project=` across pages** (as `carryLayers` carries the Assistant), with one control in the top bar. Survives
   moves and reloads of one address, but a new tab, a bookmark or another channel starts on every project.
2. **The browser's local storage.** Survives reloads in one browser. Goes against *Server-driven*: the replica may be
   dropped at any time and holds only view state in the address, and a second device would disagree.
3. **The server keeps it (chosen).** `Settings.focus` (`model::Focus { project, rev }`) is one record on the owner's settings
   row, so it needs no migration: a stored row without it reads as every project. It goes out in `Snapshot.focus` and the
   `focus_updated` push. `focus_set(project)` changes it. That call is owner-only and idempotent per request id
   (`Core::set_focus`, `crates/chains/src/focus.rs`), and it refuses a project the server does not hold. Every channel shows
   the same focus, and a reload, a new tab or a restart keeps it.

## Decision

Option 3. One `ProjectFilter` in the top bar sets the focus on every page. The board, the column beside an open chain, the
Objectives tab, At work, the merge queues, Releases, Events and Outcomes narrow to the project in focus
(`web/src/focus.ts`). The inbox needs nothing of its own: what waits for the owner is on the board. A landing is of its
chain's project, which the server names in `RepoView.projects` because a release outlives the chains it carried. An event
shows when a firing acted on a chain of the project, read from the chain's live standing, since its Chair may choose the
project after the event started it. Outcomes is computed by the server over the focused project's chains
(`crew::outcomes::of_chains`); the analyst's status stays whole, as it works on no project. At work keeps the Assistant's seat, which
serves every project. An employee's memory page reads its memory as it recalls at work in the project in
focus (`Crew::employee_book`): that project's shared memories with its own, lineage and everyone's. A project's page offers "Narrow every view to it". `Where.projectId` is the focus outside the
Projects tab, so "this project" in the owner's words, and a chain asked from the new-chain box, follow it. `?project=` is
gone.

`Focus` is view state the owner picks, not a configuration, so it carries no `by` or `why`. It is not a `Setting`. Its
`rev` counts its own changes, which is what channels compare.

## Consequences

- Two tabs show one focus. Narrowing in one narrows the other at once. A per-tab view would need the address again.
- The Rust client core holds one more singleton model (`Model::Focus`), kept like `Health`.

## Revisit when

- The Assistant should focus the owner on a project ("let's work on the storefront"). Add an Assistant tool that calls
  `set_focus`, and add `by` to `Focus` so the owner sees who moved it.
- A view of records whose project the browser cannot read live needs one the server names. Add it as `RepoView.projects`
  does.

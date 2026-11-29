# 0144. The project in focus narrows every view, and the server keeps it

Status: accepted, 2026-11-29. Amends ADR-0108, point 7 (the board and Objectives narrowed by `?project=<id>`). Source: the
owner, 2026-11-29, "support global project persistent filter"; revised the same day on review ("is what we did right?",
"do all of it"): first built as one focus shared by every tab, now a project per tab with the server's focus as the default.

## Context

ADR-0108 narrowed the board, the column beside an open chain and the Objectives tab to one project with `?project=<id>`,
view state in the address. Each of those views had its own filter control. A move to another page dropped the parameter, a
fresh visit to `/` started on every project, and a second tab or channel knew nothing of it. An owner working on one
product picked it again on almost every page.

The first build of this record kept one focus on the server and narrowed every tab to it. Review found three faults: two
tabs could not show two projects (a tab on the storefront and one on everything, side by side); a narrowed board hid what
needed the owner in other projects, which breaks "what waits shows where he looks"; and each view read a chain's project its
own way, so a landing or an event of an archived chain fell out of every project.

## Options

1. **Carry `?project=` across pages only.** Survives moves and reloads of one address, but a new tab, a bookmark or another
   channel starts on every project.
2. **One focus on the server for every tab.** Every channel agrees, but tabs cannot differ, and a pick in one tab moves the
   page under the owner's eyes in another.
3. **A project per tab, the server's focus as its default (chosen).** The tab's project is view state in its address
   (`?project=<id>`, or `?project=all` for every project), carried on every move (`nav.ts carryLayers`), the same page too.
   A tab that names none (a fresh visit, a bookmark, a link an agent wrote) settles on `Settings.focus`, which the server
   keeps: the last pick in any tab, or where the Assistant moved it.

## Decision

Option 3.

- **The focus.** `model::Focus { project, by, why, rev }` is one record on the owner's settings row, so it needs no
  migration: a stored row without it reads as every project. It goes out in `Snapshot.focus` and the `focus_updated` push.
  One path moves it, `Core::move_focus` (`crates/chains/src/focus.rs`), which refuses a project the server does not hold and
  records who moved it and why. The owner's `focus_set(project)` calls it through `Core::set_focus`, owner-only and
  idempotent per request id.
- **The Assistant moves it on his word.** Its tool `focus_project { project, why }` ("let's work on the storefront") calls
  `move_focus` with the Assistant as `by`. Every open tab of his follows a move whose `by` is the Assistant, since what he
  said to it is about every page he has open; a pick in one tab moves only that tab and the default.
- **One control.** `ProjectFilter` in the top bar picks the tab's project and makes it the focus (`useProjectPick`). It
  counts what needs the owner in each project, and the total of the others on its button, so a narrowed tab never hides a
  need. A wait of no chain stays on every board.
- **One rule for a chain's project.** A chain's project is its objective's (`chains::project::project_of`, ADR-0108). The
  server names it on the live standing (`ChainStanding.project`) and, for records that outlive their chains, by chain id on
  the record: `RepoView.projects` for landings and releases, `EventRecord.projects` for the chains an event's firings acted
  on, both from `chains::project::projects_of`. The browser applies it once, `focus.ts projectOfChain`: the live standing,
  else the record's map.
- **What narrows.** The board, the column beside an open chain, the Objectives tab, At work (the Assistant's seat stays, it
  serves every project), the merge queues, Releases, Events, Outcomes and an employee's memory page. Outcomes and memory are
  read with the tab's project as a parameter (`outcomes_get(.., project)`, `employee_memory(id, project)`): Outcomes counts
  that project's chains, while the analyst's status stays whole, as it works on no project; memory is read as the employee
  recalls at work in that project (`Crew::employee_book`). A narrowed page that shows nothing says so and names how many
  records other projects hold.
- **"This project".** `Where.projectId` is the tab's project outside the Projects tab, so "this project" in the owner's
  words, and a chain asked from the new-chain box, follow it; the box can drop it for one chain so its Chair chooses. A
  project's page offers "Work on it", which opens the board narrowed to it.

## Consequences

- Two tabs can show two projects. A fresh tab opens where the owner last worked, on every channel.
- A move by the Assistant changes every tab at once, which the owner asked for in words; his own pick never moves another
  tab.
- The Rust client core holds one more singleton model (`Model::Focus`), kept like `Health`.

## Revisit when

- A record type outlives its chains and needs narrowing: add a `projects` map from `projects_of` to it, as `RepoView` and
  `EventRecord` do.
- Narrowing should apply to a channel without an address (a chat channel): it reads `Settings.focus` directly.

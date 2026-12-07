# 0146. A folder in place is held until its change lands

Status: accepted, 2026-12-04. Amends ADR-0137 ("One chain per folder"). Source: the owner, 2026-12-04, "chain này bị
lỗi, nó không chịu work với folder kia" (this chain is broken, it will not work with that folder), on chain
`ch_1fe1386bdaeb`.

## Context

ADR-0137 held a folder worked in place for one chain until that chain was done. A chain is not done when its change
lands: it watches the landing, a release or a reading, often for a day. `ch_63084a6ef993` landed its fix in the Remit
folder and subscribed to its landing until the next evening; every chain opened on the project in that time was refused
the project's only repository, and its Chair asked the owner to finish the other chain. A project whose repository is
worked in place (ADR-0142) could run one chain a day.

The hold exists so two chains' unapproved edits never share a checkpoint diff. A chain whose change is on the folder has
no unapproved edit there.

## Options

1. **A queue of chains for the folder** (ADR-0137's *Revisit when*). The second chain waits in line instead of being
   refused. It still waits a day behind a chain that changes nothing.
2. **The holder lets go by a tool.** The Chair calls a release once it landed. One more thing a brief must teach, and a
   Chair that forgets blocks the project as before.
3. **The hold is what it protects: unlanded work.** A chain holds the folder while it has work there that is not on it,
   derived from records that exist. Nothing new is stored and nothing is asked of an agent.

## Decision

Option 3.

- **Hold.** A chain holds a folder it opened in place while it is not done and a land of it is running, its newest
  version there is not `landed`, or it has no version yet (`checkpoint::holds`). When its version lands the folder is
  free; a chain that lands again holds it again from that land.
- **Who is refused.** `open_repo`, `land` and `restore_checkpoint` refuse a folder another chain holds, naming the chain
  and saying the folder is free once that change lands; the Chair subscribes and tries again.
- **Where a version is measured from.** The chain's open checkpoint until a version of its own landed; after that the
  folder's newest landed version, whichever chain landed it (`checkpoint::measured_from`), so a chain that lands again
  does not carry another chain's approved change in its diff. In a folder that is a Git repository, what its branch
  committed since that base (another session, the user) is folded into it: a path the version holds exactly as the
  branch's HEAD does is not the chain's change (`checkpoint::on_branch`, `Shadow::fold`, under `refs/bases/`). Without
  it, a chain on the shared checkout carried every commit made on master meanwhile, and its rails gate fired on them.

## Consequences

- A chain that watches what it landed blocks nobody; the next chain on the project opens the folder at once.
- A chain that landed and edits the folder again without landing holds nothing: another chain may open the folder, and
  those edits fall into that chain's open checkpoint, as the user's own edits do (ADR-0137).
- A restore to a checkpoint older than another chain's landed version writes that version out of the folder; it is
  refused only while that chain holds the folder.

## Revisit when

- Chains often meet a held folder: the queue of option 1, woken by the landing instead of a time.
- A chain needs the folder for a second version before it starts editing: an explicit re-open that holds from then.
- A restore must not undo another chain's landed version: refuse a checkpoint older than it.

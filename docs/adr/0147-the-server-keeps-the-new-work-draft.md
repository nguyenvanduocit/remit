# ADR-0147: The server keeps the New work draft

## Context

New work opens before a chain or its Chair exists. Its unsent intent and project must survive closing the dialog, reloading and opening a second channel. Message drafts require a real card in their home; the constraint protects their recipient and remains useful.

## Options

1. Extend every message draft into a union of message and chain-creation targets. This changes the meaning of home, recipient, attachments and mentor authorship throughout the existing draft path.
2. Keep one typed NewWorkDraft for the owner's one New work composer, using the same revision, request and replica patterns with its own storage.

## Decision

Choose the second option. `model::NewWorkDraft` owns the intent and project together; migration 134 gives it a singleton document table. An empty id means no draft has been opened since the last Start. Saving assigns its id on the server and checks the read revision. All channels receive its saved state through snapshot and owner-only pushes.

The Rust replica owns the words awaiting acknowledgement, debounces and serializes saves, and retries a lost answer with the same request id. Closing the rendering component does not discard its state. It exposes a typed composer model including whether Start can be requested. A Start requested while saving waits in the core, which sends it only after all preceding edits have been saved. The core holds its request and submitted revision independently of the cleared draft, retries a lost answer with that same request, and holds the returned chain id for the initiating tab until that tab acknowledges navigation. The composer is projected per tab from one shared draft; retry authority and results stay with the initiating tab. A Start captures the requested content and revision; only its own save acknowledgement advances that revision, so another channel's push cannot substitute unseen words. Retry and reload capabilities are derived from typed failures in Rust. The project from the opening URL only seeds a new draft. An existing draft keeps its saved project, including an explicit choice of no project.

Each channel action carries the field the owner changed. Writing intent preserves Rust's current project;
clearing the project preserves Rust's current intent. These typed actions use the same save path, so an input
following Clear project before a model round trip keeps the explicit choice of no project.

Start receives the saved revision and queues its chain while consuming that revision in the same SQLite transaction. Its chain id derives from the server-issued draft id, so concurrent starts prepare one workplace rather than leaving an unused directory for the losing transaction. A stale save, another tab's Start and a replay with a new request id cannot consume it again. The existing request service answers a retry with the same result. A conflict keeps unsaved words visible and reports the failure; explicitly reloading the saved copy replaces them. A failed creation leaves the draft intact because the transaction rolls back.

## Consequences

A single New work draft is shared across tabs, matching the existing one-composer-per-recipient model. The UI renders Rust's composer and forwards edits; it owns no intent, project override or save ordering. No browser storage is added. As for message drafts, words not yet acknowledged cannot be recovered from the server after the whole client process is lost; the saving state makes this boundary visible.

## Revisit when

Multiple independently composed New work requests need their own named drafts. The existing revision and request boundaries are the seam for richer conflict recovery. If owner-only channel authorization changes, revisit access controls on new_work_get/save/start and its snapshot/push audience; mentors currently cannot read or mutate the owner's draft. Additional limits and abuse controls wait for requested hardening.

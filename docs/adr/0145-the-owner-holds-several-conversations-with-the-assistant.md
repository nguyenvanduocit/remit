# 0145. The owner holds several conversations with the Assistant

Status: accepted, 2026-11-29. Amends the Assistant's "one conversation" (design.md, The Assistant). Source: the owner,
2026-11-29, "cách để assistant có thể hỗ trợ multiple thread/conversation" (how the Assistant can hold several
threads/conversations).

## Context

The Assistant was one record with one card, and that card's stream was the whole conversation. Everything went into it:
the owner's questions on unrelated topics, the items Remit puts to the Assistant (`fire_assist`, ADR-0087), the
overturns and digests, and agents' replies to what it sent. A long piece of work (planning a review) and a quick question
(what waits on me) shared one session, one context window and one recap, and the owner could not keep two pieces of work
apart or run them side by side.

Session, stream, drafts, recap, start over, context fill, model and effort, and the spin rail were already per card.
`prompt_assistant` already took the card from the draft. The Assistant's home already held other cards (subagents a
session spawned, origin `spawned`).

## Options

1. **A `Conversation` entity** pointing at a card. It would own nothing a card does not already own (session, stream,
   drafts, runtime, standing, seat), so one concept would have two owners.
2. **One card, threads inside its stream.** One session cannot hold two contexts at once; side-by-side work is impossible.
3. **A conversation is a card of the Assistant's home (chosen).** Every card of origin `assistant` there is one
   conversation, with its own session and stream.

## Decision

Option 3.

- **Main conversation.** `Assistant.card_id` stays, and is the main conversation: it takes what Remit puts to the
  Assistant (`fire_assist`, overturns, digests, Remit's own inbox items such as a login) and inbox items of no open
  conversation. It is never closed.
- **Open and close.** The owner opens one with `assistant_conversation_start` (a new card on the main conversation's model
  and effort, idempotent per request id) and closes one with `assistant_conversation_close`: its session ends, the messages
  waiting for it are dropped, and `Card.archived_at` is set (the pattern of `Chain.archived_at`). A closed conversation
  takes no message and is shown no longer; its stream stays recorded. Closing is refused while an inbox item waits in it,
  since nothing else would take the item's answer. `Card::open_conversation` is the one rule for which cards are
  conversations; `chains::assistant::conversations` lists them, the main one first.
- **Names.** A new conversation is "Untitled" until the owner's first message to it, whose first line (60 characters)
  becomes `card.name` (`title_of`). The Assistant then names it itself with `name_conversation`, a tool only a
  conversation other than the main one holds: once its subject is clear, and again when it moves to another (amended the
  same day on the owner's question "name của conversation có thể tự rename không?").
- **Replies.** An agent's reply to what a conversation sent goes back to that conversation (the sender card in the
  message's `by`), or to the main one once it is closed.
- **Per conversation.** `where_is_owner` reads where the owner wrote from in the calling conversation; the runtime is set
  per conversation (`assistant_set_runtime(card_id, ..)`); At work shows a seat per conversation at work.
- **Contract.** `AssistantView { assistant, conversations: [Conversation { card, agent }], drafts }`. The client core holds
  `Model::AssistantCards` and `Model::AssistantAgents` by card id and one stream per opened conversation,
  `Model::AssistantEvents(card)`, routed by the event's card, so a child's events no longer join the main stream.
- **The web app.** A tab shows one conversation, named in its address (`?assistantCard=`, carried across pages like the
  other layers; the main one when none). The panel's title is a menu of the open conversations with "New conversation";
  a conversation other than the main one has a close button. The top bar's button says the standing of a conversation that
  needs the owner, else one at work. The desktop app shows the main conversation.
- **Shared.** Memory, the Decisions feed and the seen mark stay the Assistant's, across its conversations.

## Consequences

- Two pieces of work run side by side, each with its own context and recap.
- Every open conversation is in the snapshot; closing is what bounds the list.
- All of the Assistant's conversations write under one lock (`standalone_mu`), one change at a time.

## Revisit when

- The owner wants a closed conversation back: an unarchive action clears `archived_at`, and a page lists closed ones.
- Items put to the Assistant should go to the conversation about them rather than the main one.
- The writer lock is contended by several conversations at work: give each card its own writer.
- The desktop app needs more than the main conversation.

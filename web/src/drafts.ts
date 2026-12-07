// The owner's unsent words, browser side. The server keeps them (Draft): the replica of their home holds them (the open
// chain's, or the Assistant's), kept live by pushes, so every page shows the same words and a reload shows them as last
// saved. The core holds what the owner has typed that the server does not have yet (the `typed` model), laid over the
// server's copy until its save is answered, saves it after a pause, keeps a draft's saves and its deletion in the order
// they were made, and sends drafts only once the server has what was typed in them (replica.ts). Read and asked here.
import { computed, toValue, type MaybeRefOrGetter } from 'vue';
import type { MessageTarget } from './core/client';
import type { Draft, DraftInput, AttachmentRef } from './core/generated/types.generated';
import type { MessageBox, Pending } from './core/generated/replica/types.generated';
import { assistant } from './assistant';
import { opened } from './openChain';
import { inOrder } from './core/client';
import { ask, sendMessage, useModel } from './replica';

const typedRows = useModel<DraftInput>({ model: 'typed' });
const typed = inOrder(typedRows);
// The owner's sends the server has not taken yet (ADR-0094): their drafts leave their box and show as pending rows.
const outbox = inOrder(useModel<Pending>({ model: 'outbox' }));
const outgoing = computed(() => new Set(outbox.value.flatMap((p) => p.drafts)));

/** The owner's sends on their way that wait for the link, for the banner's count. */
export const queued = computed(() => outbox.value.filter((p) => p.status === 'waiting').length);

// An id the page names before the server has the thing (an attachment being uploaded): 128 random bits.
export const newDraftId = (): string => Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');

// The words a draft shows: what the owner typed, else what the server has.
export const textOf = (d: { id: string; text: string }): string => typedRows.rows.get(d.id)?.text ?? d.text;

const NONE: readonly Draft[] = [];
// The owner's drafts the server keeps for a home, as its replica holds them: none for a home that is not held.
function draftsOf(home: string): readonly Draft[] {
  if (assistant.view?.assistant.id === home) return assistant.view.drafts;
  return opened.view?.chain.chain.id === home ? opened.view.drafts : NONE;
}

// A box that holds one draft: an agent's composer (a chain's, or the Assistant's), by the card the message is to.
export type Box = MessageBox;
const inBox = (b: Box) => (d: DraftInput) => d.home === b.home && d.cardId === b.cardId;

// The draft in a box: the words and attachments typed in it, else the server's; none until the owner writes. A draft being
// sent is not in its box: it shows as a pending row (the box's `pending`).
function boxDraft(b: Box): Pick<DraftInput, 'text' | 'attachments'> {
  const mine = (d: DraftInput) => inBox(b)(d) && !outgoing.value.has(d.id);
  return typed.value.find(mine) ?? draftsOf(b.home).find(mine) ?? { text: '', attachments: [] };
}

// Where a box's sends show: its name among the boxes of the page.
const boxKey = (b: Box): string => `${b.home}:${b.cardId}`;

// A box's sends on their way, for wherever they show: under the box, or at the end of the stream they join.
export const pendingIn = (box: MaybeRefOrGetter<Box>) => computed(() => outbox.value.filter((p) => p.at === boxKey(toValue(box))));

// A pending send tried again (it failed), or taken back to edit: its words go back in their box.
export const resend = (id: string): void => ask({ ask: 'resend', id });
export const unsend = (id: string): void => ask({ ask: 'unsend', id });

// Words put in a box for the owner to finish, as a draft the server keeps like his own: a box that holds words of his keeps them.
export function prefill(box: Box, words: string): void {
  ask({ ask: 'prefillMessage', box, text: words });
}

// The owner's words and attachments in a box, saved as he writes them, the send that gives the replica the addressed message,
// and the box's sends on their way (`pending`). `send` never holds the box: the words leave it at once for a pending
// row, and go when the link is up (the core's outbox, ADR-0094). It answers whether they went; when they did not, the
// row says why and the owner tries again or takes them back to edit.
export function useDraftBox(box: MaybeRefOrGetter<Box>) {
  const current = computed(() => boxDraft(toValue(box)));
  const text = computed(() => current.value.text);
  const attachments = computed(() => current.value.attachments ?? []);
  const pending = pendingIn(box);
  const write = (text: string) => ask({ ask: 'writeMessage', box: toValue(box), text });
  const attach = (attachment: AttachmentRef) => ask({ ask: 'addMessageAttachment', box: toValue(box), attachment });
  const unattach = (id: string) => ask({ ask: 'removeMessageAttachment', box: toValue(box), id });
  function send(target: MessageTarget, words = text.value): Promise<boolean> {
    return sendMessage(toValue(box), words, target).then(
      () => true,
      () => false,
    );
  }
  return { text, attachments, pending, write, attach, unattach, send };
}

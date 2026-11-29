// The replica of the Assistant, the owner's agent for the whole app: the conversations he holds with it (each a card and
// where it stands, its main one first), his unsent words in each, the stream of each conversation he opened, and its
// feed: what it decided for the owner (ADR-0062), which the server sends whole each time it moves. The core keeps it
// (replica.ts): the snapshot brings the view and the feed, pushes for its home change them, and a conversation's stream is
// asked for when the owner first opens that conversation (loadConversation), and again after a reconnect once it has
// been. Drawn here as the core hands its models; nothing here is decided in the browser.
import { computed, effectScope, shallowRef, toValue, watch, type ComputedRef, type MaybeRefOrGetter } from 'vue';
import type { AgentStanding, Assistant, AssistantFeed, AssistantView, Card, Conversation, Draft, EventRead, InboxItem } from './core/generated/types.generated';
import type { Freshness } from './core/generated/replica/types.generated';
import { inOrder, oneOf, type Shown } from './core/client';
import { catalog } from './catalog';
import { ask, coreState, useModel } from './replica';

export interface AssistantReplica {
  readonly view: AssistantView | null; // none until the first snapshot
  readonly feed: AssistantFeed | null; // none until the first snapshot
}

const me = useModel<Assistant>({ model: 'assistant' });
const cards = inOrder(useModel<Card>({ model: 'assistantCards' }));
const agents = useModel<AgentStanding>({ model: 'assistantAgents' });
const feed = useModel<AssistantFeed>({ model: 'assistantFeed' });
const drafts = inOrder(useModel<Draft>({ model: 'assistantDrafts' }));

const view = computed((): AssistantView | null => {
  const a = oneOf(me);
  if (!a) return null;
  const conversations = cards.value.flatMap((card): Conversation[] => {
    const agent = agents.rows.get(card.id);
    return agent ? [{ card, agent }] : [];
  });
  return conversations.length ? { assistant: a, conversations, drafts: drafts.value } : null;
});

export const assistant: AssistantReplica = {
  get view() {
    return view.value;
  },
  get feed() {
    return oneOf(feed);
  },
};

// The conversation card id names, else the main one (the one the server lists first): what a tab shows of the Assistant.
export function conversationOf(v: AssistantView, cardId: string | undefined): Conversation | undefined {
  return v.conversations.find((c) => c.card.id === cardId) ?? v.conversations[0];
}

// What the Assistant's button says of it: a conversation that waits on the owner or failed, else one at work, else the
// main one, each as the server stands it.
export const assistantStanding = computed((): AgentStanding | undefined => {
  const all = view.value?.conversations.map((c) => c.agent) ?? [];
  return all.find((a) => a.tone === 'needs' || a.tone === 'failed') ?? all.find((a) => a.tone === 'running') ?? all[0];
});

// Asks for the stream of conversation cardId; a reconnect asks again once it has been asked for.
export function loadConversation(cardId: string): void {
  ask({ ask: 'loadAssistant', card: cardId });
}

// Whether the stream of conversation cardId has been answered.
export const conversationLoaded = (cardId: string): boolean => coreState.value?.assistantLoaded.includes(cardId) ?? false;

// The stream of the conversation cardId names now, oldest first, and how current it is: drawn while the caller's scope
// lives, so a panel that moves to another conversation hides the stream it drew.
export function useConversationStream(cardId: MaybeRefOrGetter<string>): { events: ComputedRef<readonly EventRead[]>; status: ComputedRef<Freshness | undefined> } {
  const shown = shallowRef<Shown<EventRead>>();
  watch(
    () => toValue(cardId),
    (card, _, onCleanup) => {
      const scope = effectScope(true);
      shown.value = scope.run(() => useModel<EventRead>({ model: 'assistantEvents', card }));
      onCleanup(() => scope.stop());
    },
    { immediate: true },
  );
  return {
    events: computed(() => (shown.value ? [...shown.value.rows.values()] : [])),
    status: computed(() => shown.value?.status.value),
  };
}

const NO_ITEMS: readonly InboxItem[] = [];
// What waits on the owner in a conversation (its standing's `waiting`), as the inbox holds it.
export function waitingIn(c: Conversation | undefined): readonly InboxItem[] {
  const ids = c?.agent.waiting ?? [];
  return ids.length ? catalog.inbox.filter((i) => ids.includes(i.id)) : NO_ITEMS;
}

<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import ChainPage from './ChainPage.vue';
import EmptyState from './EmptyState.vue';
import Icon from './Icon.vue';
import AgentBadge from './AgentBadge.vue';
import AgentStandingBadge from './AgentStandingBadge.vue';
import ChainContext from './ChainContext.vue';
import StopAgent from './StopAgent.vue';
import PageBody from './PageBody.vue';
import Spinner from './Spinner.vue';
import CardDrawer from './CardDrawer.vue';
import { catalog, listed } from '../catalog';
import { agentOf, chairOf, opened, openChain } from '../openChain';
import { session } from '../session';
import { defaultTab, onScreen, useSelected, useWorkContext } from '../nav';
import { usePaneFocus } from '../panels';
import { agentName } from '../ui';
import { Button } from '@/components/ui/button';
import type { Chain } from '../core/generated/types.generated';

// An open chain: the board's column that holds it, the chain's page (until it is loaded, that it opens) and the drawer of
// the agent picked in it. The address is the only thing that opens a chain: /chains/<id> opens that one, and a chain
// without a tab gets its default one, the Overview.
const route = useRoute();
const router = useRouter();
const routeId = computed(() => (typeof route.params.id === 'string' ? route.params.id : undefined));
const settle = (c: Pick<Chain, 'id'>) => router.replace({ name: 'chain', params: { id: c.id, tab: defaultTab }, query: route.query });

watch(
  routeId,
  (id) => {
    if (!id) return;
    if (opened.view?.chain.chain.id === id || opened.opening === id) return;
    openChain(id);
  },
  { immediate: true },
);
// The chain the address names could not be opened (the core says why) and the server does not list it: it is gone, and the
// address moves on to the board. One it lists that could not be loaded now (the connection dropped, no answer in time)
// keeps its address: the core opens it again when the connection is back.
watch(
  () => {
    const id = routeId.value;
    return !!id && catalog.loaded && session.link.phase === 'live' && !opened.opening && opened.view?.chain.chain.id !== id && !listed(id);
  },
  (gone) => gone && void router.replace({ name: 'board', query: route.query }),
);
// The tab, once the chain the address names is known.
watch(
  () => [routeId.value, route.params.tab, opened.view?.chain.chain] as const,
  ([id, tab, open]) => {
    if (id && !tab && open?.id === id) void settle(open);
  },
  { immediate: true },
);
// The chain the address names was open and is closed: the server deleted it (the core closes it), so the address moves
// on to the board. Being listed does not say it: an archived chain never is, and opening one leaves a listed chain.
watch(
  () => opened.view?.chain.chain.id,
  (open, was) => {
    if (was && !open && was === routeId.value) void router.replace({ name: 'board', query: route.query });
  },
);

// What is on screen of the chain the address names; while another is on its way, the old one steps back (ListPage busy). With no
// old one on screen there is nothing to step back, and the line that says the chain is opening is read at full strength.
const screen = computed(() => onScreen(opened.view?.chain.chain.id, routeId.value ?? '', opened.opening));
const view = computed(() => (screen.value.shows && !screen.value.switching ? opened.view : null));

const selected = useSelected();
const viewingAgent = computed(() => typeof route.query.card === 'string' && route.query.workview !== 'tab');
const { open: showsContext, only: contextOnly, compact, close: collapseContext } = useWorkContext();
const root = ref<HTMLElement>();
const pane = computed(() => contextOnly.value ? 'context' : viewingAgent.value ? 'agent' : 'chain');
usePaneFocus(pane, root);
watch(contextOnly, async (visible) => {
  if (!visible) return;
  await nextTick();
  root.value?.querySelector<HTMLElement>('#chain-context [data-pane-focus]')?.focus();
});
function closeContext() {
  collapseContext();
  document.querySelector<HTMLElement>('[data-context-toggle]')?.focus();
}
const selectedCard = computed(() => {
  const v = view.value;
  if (!v) return undefined;
  return (selected.value !== 'chair' && v.cards.find((c) => c.id === selected.value)) || chairOf(v);
});
const agentPanel = computed(() => typeof route.query.panel === 'string' ? route.query.panel : 'activity');
function showPanel(panel: string) {
  if (!selectedCard.value) return;
  return router.push({
    params: { ...route.params, tab: 'live' },
    query: { ...route.query, card: selectedCard.value.id, workview: undefined, context: compact.value ? undefined : route.query.context, panel: panel === 'activity' ? undefined : panel },
  });
}
</script>

<template>
  <div ref="root" class="flex min-h-0 min-w-0 flex-1 flex-col" :aria-busy="screen.switching || undefined">
    <ChainPage v-if="view" :view="view" workspace :context-only="contextOnly" :has-context="showsContext">
      <template v-if="viewingAgent && selectedCard" #identity>
        <div class="flex min-w-0 items-center gap-2">
          <AgentBadge :agent="selectedCard.agent" :size="28" />
          <h2 class="min-w-0 truncate text-panel-title font-semibold" tabindex="-1" data-pane-focus>{{ agentName(selectedCard) }}</h2>
          <AgentStandingBadge :agent="agentOf(selectedCard.id)" />
        </div>
      </template>
      <template #agent-actions>
        <StopAgent v-if="viewingAgent && selectedCard && agentOf(selectedCard.id).stopSays" :key="selectedCard.id" :card-id="selectedCard.id" :name="agentName(selectedCard)" :reason="agentOf(selectedCard.id).stopSays" />
        <Button v-if="selectedCard && !viewingAgent" size="sm" variant="outline" @click="selected = 'chair'">Open Chair</Button>
      </template>
      <template v-if="viewingAgent && selectedCard" #conversation>
        <CardDrawer id="chains-drawer" workspace :view="view" :card="selectedCard" />
      </template>
      <template v-if="showsContext" #context>
        <ChainContext class="flex-1" :view="view" :selected="selectedCard" :active-panel="agentPanel" @close="closeContext" @select="selected = $event" @panel="showPanel" />
      </template>
    </ChainPage>
    <PageBody v-else>
      <EmptyState v-if="opened.opening" role="status" class="flex items-center gap-2"><Spinner :size="12" />Opening the chain…</EmptyState>
      <EmptyState v-else role="status" class="flex items-center gap-2"><Icon name="alert" :size="13" />This chain could not be opened. It opens once the connection is back.</EmptyState>
    </PageBody>
  </div>
</template>

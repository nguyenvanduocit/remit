<script setup lang="ts">
import { computed, useTemplateRef } from 'vue';
import { useRoute } from 'vue-router';
import { assistant, assistantStanding } from '../assistant';
import { useBoard } from '../board';
import { catalog, projectOf, standingOf } from '../catalog';
import { defaultTab, useAssistant, useNewChain } from '../nav';
import { areas, routes } from '../router';
import { session } from '../session';
import Ago from './Ago.vue';
import ChainStandingBadge from './ChainStandingBadge.vue';
import Icon from './Icon.vue';
import ProjectFilter from './ProjectFilter.vue';
import SearchBox from './SearchBox.vue';
import WorkspaceRail from './WorkspaceRail.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';

defineProps<{ narrow: boolean }>();
defineEmits<{ close: [] }>();
const route = useRoute();
const { show: newWork } = useNewChain();
const { open: assisting, toggle: toggleAssistant } = useAssistant();
const area = computed(() => route.meta.area ?? 'work');
const pages = computed(() => routes.filter((entry) => entry.meta?.area === area.value && entry.meta.tab));
const current = computed(() => route.meta.under ?? String(route.name));
const { columns, query, more } = useBoard(() => false);
const work = computed(() => columns.value.flatMap((column) => column.chains));
const activeSeats = computed(() => {
  const seats = new Map<string, NonNullable<typeof catalog.atWork>['seats'][number]>();
  for (const seat of catalog.atWork?.seats ?? []) {
    if (seat.kind !== 'assistant' && !seats.has(seat.home)) seats.set(seat.home, seat);
  }
  return seats;
});
const moreWork = computed(() => columns.value.filter((column) => column.key !== 'archived' && column.hidden > 0));
const assistantCount = computed(() => assistant.feed?.unseen ?? 0);
const workSearch = useTemplateRef<HTMLElement>('workSearch');
const workLinks = useTemplateRef<HTMLUListElement>('workLinks');

function moveThroughWork(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
  const search = workSearch.value?.querySelector('input');
  const links = Array.from(workLinks.value?.querySelectorAll('a[href]') ?? []);
  const current = links.findIndex((link) => link === event.target);
  const target = event.target === search && event.key === 'ArrowDown' ? links[0]
    : current < 0 ? undefined
    : current === 0 && event.key === 'ArrowUp' ? search
    : links[current + (event.key === 'ArrowDown' ? 1 : -1)];
  if (!(target instanceof HTMLElement)) return;
  event.preventDefault();
  target.focus();
}

function chainLink(id: string) {
  if (route.name === 'chain' && route.params.id === id) {
    return { name: 'chain', params: route.params, query: { ...route.query, nav: undefined, list: undefined, context: undefined, assistant: undefined, assistantCard: undefined, assistantPanel: undefined } };
  }
  return { name: 'chain', params: { id, tab: defaultTab }, query: { q: query.value || undefined } };
}
</script>

<template>
  <aside id="workspace-navigation" class="flex min-h-0 min-w-0 flex-1 flex-col border-r border-line bg-bg2" aria-label="Workspace navigation" @keydown="moveThroughWork">
    <header class="flex min-h-16 items-center gap-2 border-b border-line bg-well p-3">
      <ProjectFilter workspace />
      <Button v-if="narrow" variant="ghost" size="icon-sm" aria-label="Close workspace navigation" data-pane-focus @click="$emit('close')"><Icon name="x" /></Button>
    </header>
    <WorkspaceRail v-if="narrow" inline />
    <div class="grid gap-2 border-b border-line p-3">
      <div v-if="area === 'work'" ref="workSearch">
        <SearchBox v-model="query" placeholder="Find work…" label="Find work" />
      </div>
      <nav v-if="area === 'work'" aria-label="Work views" class="flex flex-wrap gap-1">
        <RouterLink class="section-link" :to="{ name: 'board', query: { list: '1', q: query || undefined } }" :aria-current="route.name === 'board' && route.query.list === '1' ? 'page' : undefined">All work</RouterLink>
        <RouterLink class="section-link" :to="{ name: 'board', query: { q: query || undefined } }" :aria-current="route.name === 'board' && route.query.list !== '1' ? 'page' : undefined">Board</RouterLink>
        <RouterLink class="section-link" :to="{ name: 'atWork' }" :aria-current="route.name === 'atWork' ? 'page' : undefined">At work</RouterLink>
      </nav>
    </div>
    <nav v-if="area !== 'work'" class="min-h-0 flex-1 overflow-auto px-2 py-3" :aria-label="areas.find((entry) => entry.id === area)?.label">
      <RouterLink v-for="entry in pages" :key="entry.name" :to="{ name: entry.name! }" class="page-link"
        :data-page="entry.name" :aria-current="current === entry.name ? 'page' : undefined">
        {{ entry.meta?.tab }}<Badge v-if="entry.name === 'subscriptions' && catalog.signals?.held" size="count" variant="needs">{{ catalog.signals.held }}</Badge>
      </RouterLink>
    </nav>
    <template v-else>
      <nav class="flex flex-wrap gap-1 px-3 pt-2" aria-label="Work management">
        <RouterLink v-for="entry in pages.filter((p) => p.name !== 'board' && p.name !== 'atWork')" :key="entry.name"
          :to="{ name: entry.name! }" class="section-link" :data-page="entry.name" :aria-current="current === entry.name ? 'page' : undefined">{{ entry.meta?.tab }}</RouterLink>
      </nav>
      <div class="flex items-center justify-between px-3 pt-3 pb-2">
        <h2 class="text-sm font-semibold">Work</h2>
        <Button variant="ghost" size="sm" :disabled="!!session.blocked" @click="newWork()"><Icon name="plus" :size="13" />New</Button>
      </div>
      <div class="min-h-0 flex-1 overflow-auto px-2 pb-3">
        <ul ref="workLinks" class="grid grid-cols-[minmax(0,1fr)] gap-0.5 pt-0.5" aria-label="Chains">
          <li v-for="chain in work" :key="chain.id" class="min-w-0">
            <RouterLink class="work-link" :to="chainLink(chain.id)" :aria-current="route.params.id === chain.id && route.name === 'chain' ? 'page' : undefined">
              <strong class="line-clamp-2 text-sm font-semibold [overflow-wrap:anywhere]">{{ chain.title }}</strong>
              <span class="flex items-center justify-between gap-1">
                <ChainStandingBadge :standing="standingOf(chain.id)" />
                <Ago class="shrink-0 text-xs text-mut" :at="chain.updatedAt" />
              </span>
              <span v-if="standingOf(chain.id).project" class="truncate text-xs text-mut">{{ projectOf(standingOf(chain.id).project)?.name }}</span>
              <span v-if="activeSeats.get(chain.id)?.doing" class="truncate text-xs text-mut" :title="activeSeats.get(chain.id)?.doing">{{ activeSeats.get(chain.id)?.name }} · {{ activeSeats.get(chain.id)?.doing }}</span>
            </RouterLink>
          </li>
        </ul>
        <p v-if="catalog.loaded && !work.length" class="px-2 py-3 text-xs text-mut">{{ query ? 'No work matches this search.' : 'No work in this workspace yet.' }}</p>
        <Button v-if="moreWork.length" size="sm" variant="ghost" class="mt-2" @click="moreWork.forEach((column) => more(column.key))">Show more work</Button>
      </div>
    </template>
    <Button variant="ghost" class="mx-2 my-1.5 shrink-0 justify-start" :aria-pressed="assisting" @click="toggleAssistant()">
      <Icon name="spark" :size="15" />Assistant
      <Badge v-if="assistantCount" size="count" variant="info">{{ assistantCount }} updates</Badge>
      <span v-else-if="assistantStanding?.tone === 'running'" class="text-xs text-mut">Running</span>
    </Button>
  </aside>
</template>

<style scoped>
.section-link[aria-current='page'], .page-link[aria-current='page'], .work-link[aria-current='page'] {
  color: var(--text);
  background: var(--panel3);
}
.section-link, .page-link, .work-link {
  color: var(--text2);
  text-decoration: none;
  border-radius: var(--control-radius-sm);
}
.section-link {
  padding: 5px 6px;
  font-size: var(--size-meta);
}
.page-link, .work-link {
  display: grid;
  gap: 3px;
  padding: 8px 10px;
}
.page-link { grid-template-columns: 1fr auto; }
.work-link {
  grid-template-columns: minmax(0, 1fr);
  border-bottom: 1px solid var(--line);
  color: var(--text);
}
.work-link:focus-visible { outline-offset: -2px; }
.section-link:hover, .page-link:hover, .work-link:hover { background: var(--panel2); }
</style>

<script setup lang="ts">
import { computed, useTemplateRef } from 'vue';
import { useRoute, type RouteLocationRaw } from 'vue-router';
import { assistant, assistantStanding } from '../assistant';
import { useBoard } from '../board';
import { catalog, feedbackUnread, projectOf, standingOf } from '../catalog';
import { defaultTab, useAssistant, useNewChain } from '../nav';
import { areas, routes } from '../router';
import { session } from '../session';
import Ago from './Ago.vue';
import ChainStandingBadge from './ChainStandingBadge.vue';
import Icon, { type IconName } from './Icon.vue';
import ProjectFilter from './ProjectFilter.vue';
import SearchBox from './SearchBox.vue';
import Tip from './Tip.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';

const props = defineProps<{ narrow: boolean; collapsed: boolean }>();
const emit = defineEmits<{ close: []; toggle: []; find: [event: MouseEvent] }>();
const route = useRoute();
const { show: newWork } = useNewChain();
const { open: assisting, toggle: toggleAssistant } = useAssistant();
const area = computed(() => route.meta.area ?? 'work');
const current = computed(() => route.meta.under ?? String(route.name));
const { columns, query, more } = useBoard(() => false);
const pageIcons: Record<string, IconName> = {
  board: 'inbox', atWork: 'agent', queues: 'merge', objectives: 'objective', projects: 'project',
  outcomes: 'chart', judgments: 'scale', feedback: 'comment', signals: 'signal', subscriptions: 'subscription',
  events: 'event', employees: 'employee', mentors: 'mentor', duels: 'judge', playbooks: 'playbook',
  agents: 'agent', skills: 'skill', tools: 'source', extensions: 'extension', accounts: 'person', clientKeys: 'key',
};
const groups = areas.map((entry) => ({
  ...entry,
  pages: routes.filter((page) => page.meta?.area === entry.id && page.meta.tab)
    .map((page) => ({ name: String(page.name), label: String(page.meta?.tab), icon: pageIcons[String(page.name)] })),
}));
groups[0].pages.unshift({ name: 'allWork', label: 'All work', icon: 'list' });
const counts = computed(() => ({
  board: { value: catalog.board?.needsYou ?? 0, label: 'need you', tone: 'needs' },
  feedback: { value: feedbackUnread.value, label: 'unread', tone: 'info' },
  subscriptions: { value: catalog.signals?.held ?? 0, label: 'held back', tone: 'needs' },
} as const));
const pageCount = (name: string) => counts.value[name as keyof typeof counts.value];
const areaCount = (id: string) => pageCount(id === 'work' ? 'board' : id === 'results' ? 'feedback' : id === 'signals' ? 'subscriptions' : '');
const allWork = computed(() => route.name === 'board' && route.query.list === '1');
function pageLink(name: string): RouteLocationRaw {
  const nav = props.collapsed ? '0' : undefined;
  if (name === 'allWork' || name === 'board') {
    return { name: 'board', query: { nav, list: name === 'allWork' ? '1' : undefined, q: query.value || undefined } };
  }
  return { name, query: { nav } };
}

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

function escapeSearch(event: KeyboardEvent) {
  if (query.value || !props.narrow) return;
  event.preventDefault();
  event.stopPropagation();
  emit('close');
}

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
  <aside id="workspace-navigation" class="flex min-h-0 min-w-0 flex-1 flex-col border-r border-line bg-bg2"
    :class="{ compact: collapsed }" aria-label="Workspace navigation" @keydown="moveThroughWork">
    <header class="flex shrink-0 items-center gap-1.5 px-2.5 pt-2.5 pb-1.5">
      <ProjectFilter v-if="!collapsed" workspace />
      <Button variant="ghost" size="icon-sm" class="shrink-0"
        :aria-label="narrow ? 'Close workspace navigation' : collapsed ? 'Expand workspace navigation' : 'Collapse workspace navigation'"
        :aria-expanded="narrow ? undefined : !collapsed" aria-controls="workspace-destinations" data-pane-focus
        @click="narrow ? $emit('close') : $emit('toggle')"><Icon :name="narrow ? 'x' : 'sidebar'" :size="16" /></Button>
    </header>
    <div ref="workSearch" class="shrink-0 px-2.5 pb-2">
      <Button v-if="collapsed" variant="ghost" size="icon-sm" aria-label="Find (⌘K)" data-sidebar-find @click="$emit('find', $event)"><Icon name="search" :size="16" /></Button>
      <SearchBox v-else v-model="query" size="sm" placeholder="Find work…" label="Find work"
        @keydown.esc.capture="escapeSearch" />
    </div>
    <div id="workspace-destinations" class="min-h-0 flex-1 overflow-y-auto px-2.5 pb-2">
      <nav v-if="collapsed" class="grid gap-1" aria-label="Areas">
        <Tip v-for="entry in areas" :key="entry.id" :text="entry.label">
          <RouterLink :to="pageLink(entry.id === 'work' ? 'allWork' : entry.first)" class="side-row compact-row"
            :data-area="entry.id" :aria-current="area === entry.id ? 'true' : undefined"
            :aria-label="areaCount(entry.id)?.value ? `${entry.label}, ${areaCount(entry.id)?.value} ${areaCount(entry.id)?.label}` : entry.label">
            <Icon :name="entry.icon" :size="17" />
            <span v-if="areaCount(entry.id)?.value" class="has-count" aria-hidden="true"></span>
          </RouterLink>
        </Tip>
      </nav>
      <template v-else>
        <nav v-if="!query" aria-label="Areas" class="grid gap-3">
          <section v-for="entry in groups" :key="entry.id" :aria-labelledby="`sidebar-${entry.id}`" class="grid gap-0.5">
            <h2 :id="`sidebar-${entry.id}`" class="side-heading">{{ entry.label }}</h2>
            <RouterLink v-for="page in entry.pages" :key="page.name" :to="pageLink(page.name)" class="side-row"
              :data-area="page.name === (entry.id === 'work' ? 'allWork' : entry.first) ? entry.id : undefined"
              :data-page="page.name"
              :aria-current="(page.name === 'allWork' ? allWork : current === page.name && !allWork) ? 'page' : undefined">
              <Icon :name="page.icon" :size="16" />
              <span class="min-w-0 flex-1 truncate">{{ page.label }}</span>
              <Badge v-if="pageCount(page.name)?.value" size="count" :variant="pageCount(page.name)?.tone"
                :aria-label="`${pageCount(page.name)?.value} ${pageCount(page.name)?.label}`">{{ pageCount(page.name)?.value }}</Badge>
            </RouterLink>
          </section>
        </nav>
        <section v-if="area === 'work' || query" aria-labelledby="sidebar-chains" :class="{ 'mt-3': !query }">
          <header class="flex items-center justify-between">
            <h2 id="sidebar-chains" class="side-heading">{{ query ? 'Search results' : 'Chains' }}</h2>
            <Button v-if="!query" variant="ghost" size="icon-sm" aria-label="New work" :disabled="!!session.blocked" @click="newWork()"><Icon name="plus" :size="15" /></Button>
          </header>
          <ul ref="workLinks" class="grid grid-cols-[minmax(0,1fr)] gap-0.5" aria-label="Chains">
            <li v-for="chain in work" :key="chain.id" class="min-w-0">
              <RouterLink class="work-link" :to="chainLink(chain.id)" :aria-current="route.params.id === chain.id && route.name === 'chain' ? 'page' : undefined">
                <span class="flex min-w-0 items-center gap-2">
                  <Icon name="chain" class="shrink-0 text-mut" :size="16" />
                  <strong class="min-w-0 truncate text-sm font-medium" :title="chain.title">{{ chain.title }}</strong>
                </span>
                <span class="flex flex-wrap items-center gap-x-2 gap-y-1">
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
        </section>
      </template>
    </div>
    <footer class="shrink-0 border-t border-line p-2">
      <button type="button" class="side-row w-full" :class="{ 'compact-row': collapsed }" :aria-pressed="assisting"
        :aria-label="assistantCount ? `Assistant, ${assistantCount} updates` : 'Assistant'" @click="toggleAssistant()">
        <Icon name="spark" :size="16" />
        <span v-if="!collapsed" class="flex-1 text-left">Assistant</span>
        <span v-if="assistantCount && collapsed" class="has-count" aria-hidden="true"></span>
        <Badge v-else-if="assistantCount" size="count" variant="info">{{ assistantCount }}</Badge>
        <span v-else-if="!collapsed && assistantStanding?.tone === 'running'" class="text-xs text-mut">Running</span>
      </button>
    </footer>
  </aside>
</template>

<style scoped>
.side-heading {
  padding: 4px 8px;
  color: var(--mut);
  font-size: var(--size-meta);
  font-weight: 600;
}
.side-row, .work-link {
  color: var(--text2);
  text-decoration: none;
  border-radius: var(--control-radius-sm);
}
.side-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 30px;
  padding: 3px 8px;
  font-size: var(--size-body);
}
.side-row svg { flex-shrink: 0; }
.side-row:hover, .work-link:hover { background: var(--panel2); }
.side-row[aria-current], .side-row[aria-pressed='true'], .work-link[aria-current] {
  color: var(--text);
  background: var(--panel3);
}
.side-row[aria-current] svg, .side-row[aria-pressed='true'] svg { color: var(--blue-text); }
.compact > header, .compact > div, .compact > footer { padding-inline: 6px; }
.compact > header { justify-content: center; }
.compact > div > button { display: flex; margin-inline: auto; }
.compact-row {
  position: relative;
  min-height: 34px;
  justify-content: center;
  padding-inline: 0;
}
.has-count {
  position: absolute;
  inset: 4px 4px auto auto;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--blue-text);
}
.work-link {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 3px;
  padding: 7px 8px;
}
.side-row:focus-visible, .work-link:focus-visible { outline-offset: -2px; }
@media (width < 900px) {
  .side-row { min-height: 40px; }
}
</style>

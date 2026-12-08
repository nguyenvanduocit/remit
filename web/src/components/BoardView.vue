<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useEventListener, useResizeObserver } from '@vueuse/core';
import { useRoute } from 'vue-router';
import { useBoard } from '../board';
import { defaultTab, useNewChain, useQueryRef } from '../nav';
import { catalog, projectOf, standingOf } from '../catalog';
import { session } from '../session';
import BoardColumn from './BoardColumn.vue';
import ChainStandingBadge from './ChainStandingBadge.vue';
import Ago from './Ago.vue';
import EmptyPage from './EmptyPage.vue';
import Icon from './Icon.vue';
import PageTabs from './PageTabs.vue';
import SearchBox from './SearchBox.vue';
import Tip from './Tip.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';

// Every chain on one calm board, laid out by the server (catalog.board): what waits for you (in the order you should look:
// what blocks an agent first, longest wait first; each card says how soon, why and since when),
// what runs, what waits (to check back, or on people's replies), what is queued, what is done, and last what was put away.
// What waits for you from no chain (files a deleted chain left, the idle watchdog) is in the first column too; what the
// Assistant asks is with that agent, not here. Search and project scope narrow every column. A card opens its chain beside the work navigator.
//
// The board shows as many whole columns as the window holds (never one cut at its edge) and snaps to a column as it scrolls;
// at the edge where columns lie out of view, a fade and a button name them and bring the next one in. A window too narrow for
// two shows one column, and a row of the columns' names above it says which one it is and goes to any other. Where the strip
// is scrolled is view state of the page, kept by the browser as any scroll is, not in the URL.
const { columns, query, more } = useBoard(() => true);
const { show: startWork } = useNewChain();
const route = useRoute();
const allWork = computed(() => route.query.list === '1');
const listGroup = useQueryRef<string>('group', '');
const selectedColumn = computed(() => columns.value.find((col) => col.key === listGroup.value));
const listColumns = computed(() => selectedColumn.value ? [selectedColumn.value] : columns.value);
const rows = computed(() => listColumns.value.flatMap((col) => col.chains));
const agentsByWork = computed(() => {
  const names = new Map<string, Set<string>>();
  for (const seat of catalog.atWork?.seats ?? []) {
    if (seat.kind === 'assistant') continue;
    if (!names.has(seat.home)) names.set(seat.home, new Set());
    names.get(seat.home)!.add(seat.name);
  }
  return names;
});

const strip = ref<HTMLElement>();
const first = ref(0);
const shown = ref(1);
// The width of one column with its gutter, and the index of the first column in view and how many are, read off the strip.
function measure() {
  const el = strip.value;
  const col = el?.firstElementChild as HTMLElement | null | undefined;
  if (!el || !col) return;
  const step = col.offsetWidth + parseFloat(getComputedStyle(el).columnGap);
  first.value = Math.round(el.scrollLeft / step);
  shown.value = Math.max(1, Math.round((el.clientWidth - parseFloat(getComputedStyle(el).paddingLeft) * 2 + step - col.offsetWidth) / step));
}
useResizeObserver(strip, measure);
useEventListener(strip, 'scroll', measure, { passive: true });
const before = computed(() => columns.value.slice(0, first.value));
const after = computed(() => columns.value.slice(first.value + shown.value));
const names = (cols: readonly { label: string }[]) => cols.map((c) => c.label).join(', ');
// The switcher's name for the column in view stays whole in its own row, however the strip got there (a tap, a swipe).
const switcher = ref<HTMLElement>();
watch(first, (i) => switcher.value?.children[i]?.scrollIntoView({ block: 'nearest', inline: 'nearest' }), { flush: 'post' });
// Brings column i to the strip's start; the strip's scroll-behavior decides whether it slides (not under reduced motion).
function goTo(i: number) {
  const el = strip.value;
  const col = el?.children[i] as HTMLElement | undefined;
  if (el && col) el.scrollTo({ left: col.offsetLeft - parseFloat(getComputedStyle(el).paddingLeft) });
}
</script>

<template>
  <section class="@container flex min-h-0 flex-1 flex-col overflow-hidden">
    <PageTabs group="work">
      <template #end>
        <div class="flex w-full min-w-0 flex-wrap items-center gap-2 py-1.5">
          <nav class="flex shrink-0 items-center gap-1 rounded-lg bg-well p-1" aria-label="Work layout">
            <Button as-child size="sm" :variant="allWork ? 'secondary' : 'ghost'">
              <RouterLink :to="{ query: { ...route.query, list: '1' } }" :aria-current="allWork ? 'page' : undefined">List</RouterLink>
            </Button>
            <Button as-child size="sm" :variant="!allWork ? 'secondary' : 'ghost'">
              <RouterLink :to="{ query: { ...route.query, list: undefined, group: undefined } }" :aria-current="!allWork ? 'page' : undefined">Board</RouterLink>
            </Button>
          </nav>
          <SearchBox v-model="query" size="sm" class="ml-auto w-[320px] min-w-0 max-w-full max-[640px]:order-last max-[640px]:w-full" placeholder="Search chains…" label="Search chains" />
          <Tip v-if="!allWork || rows.length || query || selectedColumn" :text="session.blocked ?? 'Start a chain by asking its Chair'">
            <Button size="sm" class="ml-auto shrink-0 aria-disabled:cursor-not-allowed aria-disabled:opacity-50 max-[640px]:min-h-11" :aria-disabled="!!session.blocked" @click="!session.blocked && startWork()"><Icon name="plus" :size="14" />New work</Button>
          </Tip>
        </div>
      </template>
    </PageTabs>
    <EmptyPage v-if="allWork && !rows.length && !query && !selectedColumn" title="No work yet" icon="list" data-work-list>
      <template #what>Tell an agent what you want done.</template>
      <template #actions>
        <Tip :text="session.blocked ?? 'Start a chain by asking its Chair'">
          <Button size="sm" :aria-disabled="!!session.blocked" @click="!session.blocked && startWork()"><Icon name="plus" :size="14" />New work</Button>
        </Tip>
      </template>
    </EmptyPage>
    <div v-else-if="allWork" class="min-h-0 flex-1 overflow-auto px-pane py-4 max-[640px]:px-pane-narrow" data-work-list>
      <div class="mx-auto max-w-[1160px]">
        <label class="mb-4 inline-flex items-center gap-2 text-sm text-text2">
          Board column
          <select v-model="listGroup" class="min-h-9 max-w-full rounded-md border border-line3 bg-panel px-2 text-sm text-text">
            <option value="">All columns</option>
            <option v-for="column in columns" :key="column.key" :value="column.key">{{ column.label }}</option>
          </select>
        </label>
        <Table v-if="rows.length" class="work-table table-fixed">
          <TableCaption class="sr-only">All work</TableCaption>
          <TableHeader>
            <TableRow class="border-line bg-panel hover:bg-panel">
              <TableHead scope="col" class="w-[60%] @min-[42rem]:w-[46%]">Work</TableHead>
              <TableHead scope="col" class="w-[40%] @min-[42rem]:w-[22%]">Status</TableHead>
              <TableHead scope="col" class="hidden w-[20%] @min-[42rem]:table-cell">Agents at work</TableHead>
              <TableHead scope="col" class="hidden w-[12%] @min-[42rem]:table-cell">Updated</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="chain in rows" :key="chain.id" class="border-line hover:bg-panel2">
              <TableCell class="py-3 whitespace-normal [overflow-wrap:anywhere]">
                <RouterLink class="inline-block min-h-6 rounded-sm font-semibold text-text hover:underline" :to="{ name: 'chain', params: { id: chain.id, tab: defaultTab }, query: { q: query || undefined } }">{{ chain.title }}</RouterLink>
                <div class="text-xs text-mut">{{ projectOf(standingOf(chain.id).project)?.name }}</div>
                <div class="text-xs text-mut @min-[42rem]:hidden">{{ [...(agentsByWork.get(chain.id) ?? [])].join(', ') }}</div>
              </TableCell>
              <TableCell>
                <ChainStandingBadge class="max-w-full" :standing="standingOf(chain.id)" />
                <Ago :at="chain.updatedAt" class="block text-xs text-mut @min-[42rem]:hidden" />
              </TableCell>
              <TableCell class="hidden text-xs whitespace-normal text-text2 [overflow-wrap:anywhere] @min-[42rem]:table-cell">{{ [...(agentsByWork.get(chain.id) ?? [])].join(', ') || '—' }}</TableCell>
              <TableCell class="hidden text-xs text-mut @min-[42rem]:table-cell"><Ago :at="chain.updatedAt" /></TableCell>
            </TableRow>
          </TableBody>
        </Table>
        <p v-else class="py-8 text-center text-sm text-mut" role="status">{{ selectedColumn ? 'No work matches these filters.' : 'No work matches this search.' }}</p>
      </div>
      <div class="mx-auto mt-3 flex max-w-[1040px] flex-wrap gap-2">
        <Button v-for="column in listColumns.filter((col) => col.hidden > 0)" :key="column.key" variant="outline" size="sm" @click="more(column.key)">More {{ column.label.toLowerCase() }}</Button>
      </div>
    </div>
    <template v-else>
      <nav ref="switcher" class="switcher gap-1 overflow-x-auto px-pane pt-2.5" aria-label="Board columns" data-switcher>
        <Button v-for="(col, i) in columns" :key="col.key" size="sm" :variant="i === first ? 'secondary' : 'ghost'" class="flex-none" :aria-current="i === first ? 'true' : undefined" @click="goTo(i)">
          {{ col.label }}<Badge variant="quiet" size="count">{{ col.count }}</Badge>
        </Button>
      </nav>
      <div class="relative flex min-h-0 flex-1">
        <div ref="strip" class="strip grid min-h-0 flex-1 grid-flow-col gap-gutter overflow-x-auto px-pane max-[640px]:px-pane-narrow pt-2.5 pb-3.5" data-strip>
          <BoardColumn v-for="col in columns" :key="col.key" class="lane rounded-xl border border-line bg-bg2 p-2.5" :column="col" @more="more(col.key)" />
        </div>
        <div v-if="before.length" class="cue left-0" data-cue="before">
          <Tip :text="`Out of view: ${names(before)}`"><Button variant="outline" size="icon-sm" :aria-label="`Show the column before: ${before.at(-1)?.label}`" @click="goTo(first - 1)"><Icon name="chevron-left" /></Button></Tip>
        </div>
        <div v-if="after.length" class="cue right-0" data-cue="after">
          <Tip :text="`Out of view: ${names(after)}`"><Button variant="outline" size="icon-sm" :aria-label="`Show the next column: ${after[0]?.label}`" @click="goTo(first + 1)"><Icon name="chevron-right" /></Button></Tip>
        </div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.work-table :deep(th) { height: 2.75rem; font-weight: 600; color: var(--text2); }
.work-table :deep(th:first-child) { border-top-left-radius: var(--control-radius); }
.work-table :deep(th:last-child) { border-top-right-radius: var(--control-radius); }
.lane { background-image: linear-gradient(var(--panel), var(--bg2) 7rem); }

/* As many whole columns as the board's width holds, each at least 300px: the strip's width W holds n when W >= 312n + 28
   (n columns, n - 1 gutters, the strip's padding on both sides). Seven fit, they share the width. */
.strip {
  grid-auto-columns: 100%;
  scroll-snap-type: x mandatory;
  scroll-padding-inline: var(--space-pane);
  scroll-behavior: smooth;
}
@media (prefers-reduced-motion: reduce) {
  .strip { scroll-behavior: auto; }
}
.strip > * {
  scroll-snap-align: start;
}
@container (min-width: 652px) {
  .strip {
    grid-auto-columns: calc((100% - var(--space-gutter)) / 2);
  }
}
@container (min-width: 964px) {
  .strip {
    grid-auto-columns: calc((100% - 2 * var(--space-gutter)) / 3);
  }
}
@container (min-width: 1276px) {
  .strip {
    grid-auto-columns: calc((100% - 3 * var(--space-gutter)) / 4);
  }
}
@container (min-width: 1588px) {
  .strip {
    grid-auto-columns: calc((100% - 4 * var(--space-gutter)) / 5);
  }
}
@container (min-width: 1900px) {
  .strip {
    grid-auto-columns: calc((100% - 5 * var(--space-gutter)) / 6);
  }
}
@container (min-width: 2212px) {
  .strip {
    grid-auto-columns: minmax(300px, 1fr);
  }
}
/* The edge where columns lie out of view: the strip's padding there fades into the page, and a button on the edge, halfway
   down where a column is mostly empty, brings the next one in. Only the button takes the pointer. */
.cue {
  position: absolute;
  top: 0;
  bottom: 0;
  width: var(--space-pane);
  pointer-events: none;
}
.cue[data-cue='after'] {
  background: linear-gradient(to right, transparent, var(--bg));
}
.cue[data-cue='before'] {
  background: linear-gradient(to left, transparent, var(--bg));
}
.cue :deep(button) {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  box-shadow: var(--shadow-pop);
  pointer-events: auto;
}
.cue[data-cue='after'] :deep(button) {
  right: 2px;
}
.cue[data-cue='before'] :deep(button) {
  left: 2px;
}
/* One column at a time: the row of names says which and goes to any other, and the edge buttons step aside for it. */
.switcher {
  display: none;
  scroll-padding-inline: var(--space-pane);
}
@container (max-width: 641px) {
  .switcher {
    display: flex;
  }
  .cue {
    display: none;
  }
}
@media (prefers-reduced-motion: reduce) {
  .strip {
    scroll-behavior: auto;
  }
}
</style>

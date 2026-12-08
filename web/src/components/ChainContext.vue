<script setup lang="ts">
import { computed } from 'vue';
import { agentOf } from '../openChain';
import { projectOf, standingOf } from '../catalog';
import { agentName } from '../ui';
import type { Card, ChainView } from '../core/generated/types.generated';
import AgentBadge from './AgentBadge.vue';
import AgentStandingBadge from './AgentStandingBadge.vue';
import Icon from './Icon.vue';
import { Button } from '@/components/ui/button';

const props = defineProps<{ view: ChainView; selected?: Card; activePanel?: string }>();
defineEmits<{ close: []; select: [card: string]; panel: [panel: string] }>();
const chain = computed(() => props.view.chain.chain);
const project = computed(() => projectOf(standingOf(chain.value.id).project)?.name);
const selectedStanding = computed(() => props.selected && agentOf(props.selected.id));
const panels = [
  { id: 'activity', label: 'Activity' },
  { id: 'plan', label: 'Plan' },
  { id: 'session', label: 'Session' },
  { id: 'decisions', label: 'Decisions' },
  { id: 'memory', label: 'Memory' },
];
</script>

<template>
  <aside id="chain-context" class="flex min-h-0 min-w-0 flex-col border-l border-line bg-bg2" aria-label="Work context" @keydown.esc.stop="$emit('close')">
    <header class="flex shrink-0 items-center justify-between gap-2 border-b border-line bg-well px-4 py-2.5">
      <h2 class="text-panel-title font-semibold">Work context</h2>
      <Button variant="ghost" size="icon-sm" aria-label="Close work context" data-pane-focus @click="$emit('close')"><Icon name="x" :size="14" /></Button>
    </header>
    <div class="min-h-0 flex-1 overflow-auto px-4">
      <section v-if="chain.goal" class="grid gap-2 border-b border-line py-4">
        <h3 class="text-sm font-semibold">Goal</h3>
        <p class="rounded-lg border border-line bg-panel px-3 py-2 text-sm text-text2 [overflow-wrap:anywhere]">{{ chain.goal }}</p>
      </section>
      <section class="grid gap-2 border-b border-line py-4">
        <h3 class="text-sm font-semibold">Agents <span class="text-xs text-mut">{{ view.cards.length }}</span></h3>
        <ul v-if="view.cards.length" class="grid grid-cols-[minmax(0,1fr)] gap-1">
          <li v-for="card in view.cards" :key="card.id" class="min-w-0">
            <button type="button" class="grid min-h-10 w-full grid-cols-[auto_minmax(0,1fr)] items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-panel2 aria-pressed:bg-panel3"
              :aria-pressed="card.id === selected?.id" @click="$emit('select', card.id)">
              <AgentBadge :agent="card.agent" :size="24" />
              <span class="break-words font-medium">{{ agentName(card) }}</span>
              <AgentStandingBadge class="col-start-2 w-fit max-w-full" :agent="agentOf(card.id)" />
            </button>
          </li>
        </ul>
        <p v-else class="text-xs text-mut">No agent has started yet.</p>
      </section>
      <section v-if="selected && selectedStanding" class="grid gap-2 border-b border-line py-4">
        <h3 class="text-sm font-semibold">This session</h3>
        <dl class="grid grid-cols-[max-content_minmax(0,1fr)] gap-x-3 gap-y-1 text-xs">
          <dt class="text-mut">Agent</dt><dd>{{ agentName(selected) }}</dd>
          <dt v-if="selectedStanding.label" class="text-mut">State</dt><dd v-if="selectedStanding.label">{{ selectedStanding.label }}</dd>
          <dt v-if="selectedStanding.doing" class="text-mut">Activity</dt><dd v-if="selectedStanding.doing">{{ selectedStanding.doing }}</dd>
          <dt v-if="project" class="text-mut">Project</dt><dd v-if="project">{{ project }}</dd>
        </dl>
      </section>
      <nav v-if="selected" class="grid gap-0.5 py-4" aria-label="Agent panels">
        <h3 class="mb-1 text-sm font-semibold">Agent details</h3>
        <button v-for="panel in panels.filter((panel) => panel.id !== 'memory' || selectedStanding?.remembers)" :key="panel.id"
          class="flex min-h-8 items-center justify-between gap-2 rounded-md px-2 text-left text-sm text-blue-text hover:bg-panel2 aria-pressed:bg-panel3"
          type="button" :aria-pressed="panel.id === activePanel" @click="$emit('panel', panel.id)">{{ panel.label }}<Icon name="chevron-right" :size="13" /></button>
      </nav>
    </div>
  </aside>
</template>

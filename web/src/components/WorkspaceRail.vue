<script setup lang="ts">
import { computed } from 'vue';
import { useRoute } from 'vue-router';
import { catalog, feedbackUnread } from '../catalog';
import { useAssistant } from '../nav';
import { areas } from '../router';
import Icon from './Icon.vue';
import Tip from './Tip.vue';
import { Button } from '@/components/ui/button';

defineProps<{ inline?: boolean }>();
const route = useRoute();
const { open: assisting, toggle: toggleAssistant } = useAssistant();
const area = computed(() => route.meta.area ?? 'work');
const counts = computed(() => ({ work: catalog.board?.needsYou ?? 0, results: feedbackUnread.value, signals: 0, crew: 0, integrations: 0 }));
</script>

<template>
  <nav class="flex items-center" :class="inline ? 'flex-wrap gap-1 border-b border-line bg-bg2 px-2 py-1' : 'rail min-h-0 flex-col gap-2 border-r border-line bg-well py-2'" aria-label="Areas">
    <RouterLink v-if="!inline" :to="{ name: 'board', query: { list: '1' } }" class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-blue-line bg-blue-bg font-semibold text-blue-text" aria-label="Remit home">R</RouterLink>
    <Tip v-for="entry in areas" :key="entry.id" :text="entry.label">
      <RouterLink :to="{ name: entry.first, query: { list: entry.id === 'work' ? '1' : undefined, nav: inline ? '1' : undefined } }"
        class="area relative flex shrink-0 items-center justify-center rounded-md text-text2 hover:bg-panel3"
        :class="inline ? 'min-h-9 px-2 text-xs' : 'size-10'"
        :aria-current="area === entry.id ? 'page' : undefined"
        :aria-label="counts[entry.id] ? `${entry.label}, ${counts[entry.id]} ${entry.id === 'work' ? 'need you' : 'unread'}` : entry.label"
        :data-area="entry.id">
        <span v-if="inline">{{ entry.label }}</span><Icon v-else :name="entry.icon" :size="18" />
        <span v-if="counts[entry.id]" class="absolute top-0.5 right-0.5 min-w-3.5 rounded-full bg-orange px-0.5 text-center text-[10px] font-bold leading-3.5 text-well" aria-hidden="true">{{ counts[entry.id] > 9 ? '9+' : counts[entry.id] }}</span>
      </RouterLink>
    </Tip>
    <Button v-if="!inline" variant="ghost" size="icon" class="mt-auto min-h-10 w-10" :aria-pressed="assisting" aria-label="Assistant" @click="toggleAssistant()"><Icon name="spark" :size="18" /></Button>
  </nav>

</template>

<style scoped>
.rail { grid-area: rail; }
.area[aria-current='page'] { color: var(--text); background: var(--panel3); }
</style>

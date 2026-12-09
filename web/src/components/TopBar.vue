<script setup lang="ts">
import { computed } from 'vue';
import { assistant, assistantStanding } from '../assistant';
import { useAssistant } from '../nav';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import Icon from './Icon.vue';
import ProjectFilter from './ProjectFilter.vue';
import Spinner from './Spinner.vue';
import WorkloadPill from './WorkloadPill.vue';

defineProps<{ title?: string; breadcrumb?: string; navigationLabel?: string; assistantInPaneNav?: boolean }>();
defineEmits<{ find: [event: MouseEvent]; navigation: [event: MouseEvent] }>();
const { open: assisting, toggle: toggleAssistant } = useAssistant();
const assistantUnseen = computed(() => assistant.feed?.unseen ?? 0);
const assistantLabel = computed(() => {
  const standing = assistantStanding.value;
  const status = standing && ['needs', 'failed', 'running'].includes(standing.tone) ? standing.label : '';
  return ['Assistant', status, assistantUnseen.value ? `${assistantUnseen.value} updates` : ''].filter(Boolean).join(', ');
});
</script>

<template>
  <header class="flex min-h-16 flex-none flex-wrap items-center gap-x-3 gap-y-1 border-b border-line bg-bg px-pane py-2 max-[640px]:gap-x-1.5 max-[640px]:px-3">
    <Button v-if="navigationLabel" variant="ghost" size="icon-sm" :aria-label="navigationLabel" data-navigation-toggle @click="$emit('navigation', $event)"><Icon name="list" :size="17" /></Button>
    <div v-if="title" class="min-w-0 flex-1">
      <p v-if="breadcrumb" class="truncate text-xs text-mut">{{ breadcrumb }}</p>
      <h1 class="line-clamp-2 text-page-title font-[650] [overflow-wrap:anywhere] max-[899px]:text-panel-title" :title="title" tabindex="-1" data-pane-focus>{{ title }}</h1>
    </div>
    <ProjectFilter v-else />
    <WorkloadPill class="max-[899px]:hidden" />
    <Button variant="ghost" size="icon-sm" aria-label="Find (⌘K)" aria-keyshortcuts="Meta+K Control+K" data-find @click="$emit('find', $event)"><Icon name="search" :size="16" /></Button>
    <Button v-if="!assistantInPaneNav" variant="outline" size="sm" :aria-pressed="assisting" :aria-label="assistantLabel" data-assistant-toggle @click="toggleAssistant()">
      <Spinner v-if="assistantStanding?.tone === 'running'" :size="14" data-working /><Icon v-else name="spark" :size="14" />
      <span class="max-[899px]:hidden">Assistant</span><Badge v-if="assistantUnseen" size="count" variant="info" data-assistant-unseen>{{ assistantUnseen }}</Badge>
    </Button>
    <slot />
  </header>
</template>

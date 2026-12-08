<script setup lang="ts">
import { computed, ref } from 'vue';
import { useElementSize } from '@vueuse/core';
import { useRoute, useRouter } from 'vue-router';
import { DETAILS_MIN_WIDTH, listSidebar, usePaneFocus, useSinglePane } from '../panels';
import { Button } from '@/components/ui/button';
import EmptyState from './EmptyState.vue';
import PageBody from './PageBody.vue';
import PageHead from './PageHead.vue';
import Sidebar from './Sidebar.vue';
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable';

// A collection's navigator and detail. The URL chooses the open record and, on a narrow view, whether to show its list.
const props = defineProps<{ name: string; open: boolean; empty?: string; title?: string; mono?: boolean; busy?: boolean }>();
const root = ref<HTMLElement | null>(null);
const narrowWorkspace = useSinglePane();
const { width } = useElementSize(root);
const single = computed(() => narrowWorkspace.value || (width.value > 0 && width.value < listSidebar.minSize + DETAILS_MIN_WIDTH + 1));
const route = useRoute();
const router = useRouter();
const showList = (list?: '1') => void router.push({ query: { ...route.query, list } });
const pane = computed(() => {
  if (!single.value) return 'whole';
  return route.query.list === '1' || !props.open ? 'list' : 'details';
});
usePaneFocus(pane, root);
</script>

<template>
  <section ref="root" class="flex min-h-0 flex-1 flex-col" :aria-busy="busy">
    <slot name="tabs" />
    <nav v-if="single && open" class="flex shrink-0 gap-1 border-b border-line bg-well px-pane py-2 max-[640px]:px-pane-narrow" aria-label="Record view">
      <Button :data-pane-focus="pane === 'list' ? '' : undefined" :variant="pane === 'list' ? 'secondary' : 'ghost'" :aria-pressed="pane === 'list'" size="sm" @click="pane !== 'list' && showList('1')">List</Button>
      <Button :data-pane-focus="pane === 'details' ? '' : undefined" :variant="pane === 'details' ? 'secondary' : 'ghost'" :aria-pressed="pane === 'details'" size="sm" @click="pane !== 'details' && showList()">Details</Button>
      <span v-if="pane === 'list' && title" class="my-auto min-w-0 truncate pl-2 text-xs text-mut">{{ title }}</span>
    </nav>
    <ResizablePanelGroup :key="pane" class="min-h-0 flex-1" direction="horizontal" :auto-save-id="single ? undefined : name">
      <template v-if="!single || pane === 'list'">
        <ResizablePanel :id="`${name}-list`" :order="1" class="flex" v-bind="single ? {} : listSidebar">
          <slot name="sidebar">
            <Sidebar>
              <template v-if="$slots.head" #head><slot name="head" /></template>
              <slot name="list" />
            </Sidebar>
          </slot>
        </ResizablePanel>
        <ResizableHandle v-if="!single" with-handle aria-label="Resize the list" />
      </template>
      <ResizablePanel v-if="!single || pane === 'details'" :id="`${name}-page`" :order="2" class="flex" size-unit="px" :min-size="single ? 0 : DETAILS_MIN_WIDTH">
        <div class="relative flex min-w-0 flex-1 flex-col" :class="{ busy }" data-open-page>
          <div v-if="busy" class="loadbar" aria-hidden="true"><i></i></div>
          <template v-if="open">
            <PageHead v-if="title !== undefined" :title="title" :mono="mono">
              <template #standing><slot name="standing" /></template>
              <template #end>
                <slot name="actions" />
              </template>
            </PageHead>
            <slot />
          </template>
          <PageBody v-else><EmptyState><slot name="empty">{{ empty }}</slot></EmptyState></PageBody>
          <slot name="foot" />
        </div>
      </ResizablePanel>
    </ResizablePanelGroup>
  </section>
</template>

<style scoped>
/* Both wait a moment before they show, so a quick open does not blink; leaving is instant. */
.busy > :slotted(*) {
  opacity: 0.4;
  pointer-events: none;
  transition: opacity 0.15s 0.15s;
}
.loadbar {
  position: absolute;
  inset: 0 0 auto;
  z-index: 3;
  height: 2px;
  overflow: hidden;
  opacity: 0;
  animation: show 0s 0.15s forwards;
}
.loadbar i {
  position: absolute;
  inset: 0 auto 0 0;
  width: 30%;
  background: var(--blue);
  animation: slide 1s ease-in-out infinite;
}
@keyframes show {
  to {
    opacity: 1;
  }
}
@keyframes slide {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(334%);
  }
}
@media (prefers-reduced-motion: reduce) {
  .loadbar i {
    width: 100%;
    opacity: 0.5;
  }
}
</style>

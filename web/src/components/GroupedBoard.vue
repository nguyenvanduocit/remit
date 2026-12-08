<script setup lang="ts" generic="T extends { key: string; label: string; count: number }">
import { computed, ref } from 'vue';

const props = defineProps<{ columns: readonly T[] }>();
defineSlots<{ column(props: { column: T }): unknown }>();
const picked = ref('');
const active = computed({
  get: () => props.columns.find(column => column.key === picked.value)?.key
    ?? (props.columns.find(column => column.count > 0) ?? props.columns[0])?.key
    ?? '',
  set: (key: string) => { picked.value = key; },
});
</script>

<template>
  <div class="@container flex min-h-0 flex-1 flex-col">
    <label v-if="columns.length > 1" class="hidden items-center gap-2 px-pane pt-2 text-xs text-mut @max-[520px]:flex">
      Group
      <select v-model="active" class="min-h-9 min-w-0 max-w-full rounded-md border border-line3 bg-panel px-2 text-sm text-text">
        <option v-for="column in columns" :key="column.key" :value="column.key">{{ column.label }} ({{ column.count }})</option>
      </select>
    </label>
    <div class="grid min-h-0 flex-1 auto-cols-[minmax(240px,1fr)] grid-flow-col gap-2.5 overflow-x-auto px-pane pt-2.5 pb-3.5 @max-[520px]:auto-cols-[100%]" data-grouped-board>
      <template v-for="column in columns" :key="column.key">
        <div class="flex min-h-0 min-w-0 flex-col" :class="{ '@max-[520px]:hidden': column.key !== active }">
          <slot name="column" :column="column" />
        </div>
      </template>
    </div>
  </div>
</template>

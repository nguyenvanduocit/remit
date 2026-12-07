<script setup lang="ts">
import { onBeforeUnmount } from 'vue';

const props = defineProps<{
  label: string;
  controls: string;
  width: number;
  min: number;
  max: number;
  initial: number;
  side: 'left' | 'right';
}>();
const emit = defineEmits<{
  preview: [size?: number];
  resize: [size: number];
}>();
let drag: { id: number; x: number; width: number } | undefined;
const delta = (px: number) => props.side === 'left' ? px : -px;
const reset = () => emit('resize', props.initial);
onBeforeUnmount(() => { if (drag) emit('preview'); });

function down(event: PointerEvent) {
  if (event.button !== 0 || drag) return;
  const handle = event.currentTarget as HTMLElement;
  drag = { id: event.pointerId, x: event.clientX, width: props.width };
  handle.focus({ preventScroll: true });
  handle.setPointerCapture(event.pointerId);
}
function move(event: PointerEvent) {
  if (drag?.id === event.pointerId) emit('preview', drag.width + delta(event.clientX - drag.x));
}
function up(event: PointerEvent) {
  if (drag?.id !== event.pointerId) return;
  const size = drag.width + delta(event.clientX - drag.x);
  const moved = event.clientX !== drag.x;
  drag = undefined;
  if (moved) emit('resize', size);
  else emit('preview');
}
function cancel(event: PointerEvent) {
  if (drag?.id !== event.pointerId) return;
  drag = undefined;
  emit('preview');
}
function keydown(event: KeyboardEvent) {
  const step = event.shiftKey ? 32 : 16;
  const moves: Record<string, number> = {
    ArrowLeft: props.width + delta(-step), ArrowRight: props.width + delta(step),
    Home: props.min, End: props.max, Enter: props.initial,
  };
  if (!Object.hasOwn(moves, event.key)) return;
  event.preventDefault();
  event.stopPropagation();
  emit('resize', moves[event.key]!);
}
</script>

<template>
  <div role="separator" tabindex="0" class="relative z-10 grid min-w-0 cursor-col-resize touch-none select-none place-items-center bg-line focus-visible:bg-blue focus-visible:outline-none before:absolute before:inset-y-0 before:-inset-x-3 hover:bg-line3"
    :aria-label="label" :aria-controls="controls" aria-orientation="vertical" aria-keyshortcuts="ArrowLeft ArrowRight Home End Enter"
    :aria-valuemin="min" :aria-valuemax="max" :aria-valuenow="width" :aria-valuetext="`${width} pixels`"
    @pointerdown="down" @pointermove="move" @pointerup="up" @lostpointercapture="cancel" @dblclick="reset" @keydown="keydown">
    <div class="absolute h-7 w-1 rounded-full bg-line3" aria-hidden="true" />
  </div>
</template>

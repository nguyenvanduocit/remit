import { useMediaQuery } from '@vueuse/core';
import { computed, inject, nextTick, ref, watch, type InjectionKey, type Ref } from 'vue';
import { useQueryRef } from './nav';

export const useNarrowViewport = () => useMediaQuery('(width < 900px)');
export const singlePane = Symbol() as InjectionKey<Ref<boolean>>;
export const useSinglePane = () => inject(singlePane, useNarrowViewport, true);
export const workspaceNavigation: InjectionKey<true> = Symbol('workspaceNavigation');
export const workspaceContext = { defaultSize: 320, minSize: 280, maxSize: 440 } as const;
export const workspaceNavigator = { defaultSize: 320, minSize: 240, maxSize: 400 } as const;

// Move focus when changing panes removes the control that opened the next one.
export function usePaneFocus(pane: Ref<string>, root: Ref<HTMLElement | null | undefined>) {
  watch(pane, async () => {
    const previous = document.activeElement;
    if (!root.value?.contains(previous)) return;
    await nextTick();
    if (document.activeElement === document.body) {
      Array.from(root.value?.querySelectorAll<HTMLElement>('[data-pane-focus]') ?? []).find((target) => target.getClientRects().length > 0)?.focus();
    }
  });
}

// How the resizable columns start and where the owner can drag them (see ui/resizable). A list at the side (of rows, of the
// files of a skill or of a change) keeps its width in pixels as the window changes. The main column takes the remaining
// room between the list and the agent's reading pane.
export const listSidebar = { sizeUnit: 'px', defaultSize: 320, minSize: 280, maxSize: 480 } as const;
export const fileList = { sizeUnit: 'px', defaultSize: 300, minSize: 160, maxSize: 600 } as const;
export const MAIN_MIN_PERCENT = 35;
export const DETAILS_MIN_WIDTH = 480;

// Desktop split widths travel with the view. A narrower viewport clamps the rendered width without replacing its saved value.
export function useWorkspaceWidth(key: 'navw' | 'contextw', limits: { defaultSize: number; minSize: number; maxSize: number },
  available: Ref<number>) {
  const query = useQueryRef<string>(key, '');
  const preview = ref<number>();
  const max = computed(() => available.value ? Math.max(limits.minSize, Math.min(limits.maxSize, Math.floor(available.value) - DETAILS_MIN_WIDTH - 1)) : limits.maxSize);
  const clamp = (size: number) => Math.max(limits.minSize, Math.min(max.value, Math.round(size)));
  const width = computed(() => clamp(preview.value ?? (/^\d+$/.test(query.value) ? Number(query.value) : limits.defaultSize)));
  function resize(size: number) {
    const next = clamp(size);
    preview.value = undefined;
    query.value = next === Math.min(max.value, limits.defaultSize) ? '' : String(next);
  }
  return { width, max, resize, preview: (size?: number) => { preview.value = size; } };
}
// The Assistant's column, at the right of every view while it is open, from under the top bar to the window's foot. Sized in
// pixels like a list at the side: a wider window gives the view the room, not the conversation. The owner drags its left edge.
export const assistantColumn = { sizeUnit: 'px', defaultSize: 420, minSize: 320, maxSize: 720 } as const;

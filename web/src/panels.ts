import { useMediaQuery } from '@vueuse/core';
import { inject, nextTick, watch, type InjectionKey, type Ref } from 'vue';

export const useNarrowViewport = () => useMediaQuery('(width < 900px)');
export const singlePane = Symbol() as InjectionKey<Ref<boolean>>;
export const useSinglePane = () => inject(singlePane, useNarrowViewport, true);
export const workspaceNavigation: InjectionKey<true> = Symbol('workspaceNavigation');
export const workspaceContext = { sizeUnit: 'px', defaultSize: 320, minSize: 280, maxSize: 360 } as const;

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
// The Assistant's column, at the right of every view while it is open, from under the top bar to the window's foot. Sized in
// pixels like a list at the side: a wider window gives the view the room, not the conversation. The owner drags its left edge.
export const assistantColumn = { sizeUnit: 'px', defaultSize: 420, minSize: 320, maxSize: 720 } as const;

// The project every view of the work is narrowed to (ADR-0144): the board, the column beside an open chain, the Objectives
// tab and the seats at work. The server keeps it (Settings.focus), so every tab and channel shows the same project and a
// reload keeps it; picking one asks the server (focus_set) and its push narrows every page. What is of a project stays
// the server's to say (ChainStanding.project, an objective's project).
import { computed, type WritableComputedRef } from 'vue';
import { catalog } from './catalog';
import { useAct } from './act';

// The id of the project in focus, '' for every project.
export const focusedProject = computed(() => catalog.focus?.project ?? '');

// The focus as a ref a control binds: reading it is the server's copy, setting it asks the server.
export function useFocus(): WritableComputedRef<string> {
  const act = useAct();
  return computed({
    get: () => focusedProject.value,
    set: (project) => void act('focusSet', [project || null]),
  });
}

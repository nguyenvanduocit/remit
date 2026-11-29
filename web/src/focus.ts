// The project every view of the work is narrowed to (ADR-0144): the board, the column beside an open chain, the Objectives
// tab, the seats at work, the merge queues and releases, the events and the outcomes. The server keeps it (Settings.focus), so every tab and channel shows the same project and a
// reload keeps it; picking one asks the server (focus_set) and its push narrows every page. What is of a project stays
// the server's to say (ChainStanding.project, an objective's project).
import { computed, type WritableComputedRef } from 'vue';
import { catalog } from './catalog';
import { useAct } from './act';

// The id of the project in focus, '' for every project.
export const focusedProject = computed(() => catalog.focus?.project ?? '');

// Whether what is of `project` (an id the server named, undefined for none) shows while the focus is as it is: everything
// while no project is in focus, else only what is of that one.
export const inFocus = (project: string | undefined): boolean => !focusedProject.value || project === focusedProject.value;

// The focus as a ref a control binds: reading it is the server's copy, setting it asks the server.
export function useFocus(): WritableComputedRef<string> {
  const act = useAct();
  return computed({
    get: () => focusedProject.value,
    set: (project) => void act('focusSet', [project || null]),
  });
}

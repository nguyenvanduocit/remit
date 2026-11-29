// The project a tab is narrowed to (ADR-0144): ?project=<id>, or ?project=all for every project. It is view state of the
// tab and rides along as the tab moves between pages (nav.ts carryLayers), so two tabs can show two projects. A tab that
// names none (a fresh visit) settles on the owner's focus, which the server keeps (Settings.focus: his last pick in any
// tab). A pick in a tab becomes his focus too. When the Assistant moves his focus on his word, every tab of his follows
// (useTabProject). What is of a project is the server's to say: a chain's project as it stands now (ChainStanding.project),
// else as the record that names the chain says (RepoView.projects, EventRecord.projects; projectOfChain).
import { computed, watch, type ComputedRef, type WritableComputedRef } from 'vue';
import { useRoute, useRouter, type LocationQuery } from 'vue-router';
import { catalog, standingOf } from './catalog';
import { useAct } from './act';

// What the address says for every project, so a tab that chose it is not settled again.
const EVERY = 'all';

// The project a tab's query narrows to, '' for every project; the owner's focus while it names none.
export function projectIn(query: LocationQuery): string {
  const named = query.project;
  if (typeof named === 'string' && named) return named === EVERY ? '' : named;
  return catalog.focus?.project ?? '';
}

// The project this tab is narrowed to, '' for every project.
export function useProject(): ComputedRef<string> {
  const route = useRoute();
  return computed(() => projectIn(route.query));
}

// The tab's project as a control binds it: setting it narrows this tab and makes it the owner's focus, what a view he
// opens fresh starts on.
export function useProjectPick(): WritableComputedRef<string> {
  const route = useRoute();
  const router = useRouter();
  const act = useAct();
  return computed({
    get: () => projectIn(route.query),
    set: (project) => {
      void router.replace({ query: { ...route.query, project: project || EVERY } });
      void act('focusSet', [project || null]);
    },
  });
}

// Settles a tab that names no project on the owner's focus once it is loaded, and moves the tab with the focus when the
// Assistant moves it (his word, said to the Assistant, is about every page he has open). Once, in the shell.
export function useTabProject(): void {
  const route = useRoute();
  const router = useRouter();
  const pin = (project: string) => void router.replace({ query: { ...route.query, project: project || EVERY } });
  watch(
    () => catalog.loaded && route.query.project === undefined,
    (unset) => unset && pin(catalog.focus?.project ?? ''),
    { immediate: true },
  );
  watch(
    () => catalog.focus,
    (now, was) => {
      if (now && was && now.rev > was.rev && now.by?.kind === 'assistant') pin(now.project ?? '');
    },
  );
}

// Whether what is of `project` (undefined: of none) shows in a tab narrowed to `narrowed` ('' : every project).
export const shows = (narrowed: string, project: string | undefined): boolean => !narrowed || project === narrowed;

// The project of chain `id`: as it stands now, else as the record that names it says (`named`, by chain id), for a chain
// the board no longer holds (archived, or never read).
export const projectOfChain = (id: string, named?: Readonly<Record<string, string>>): string | undefined => standingOf(id).project ?? named?.[id];

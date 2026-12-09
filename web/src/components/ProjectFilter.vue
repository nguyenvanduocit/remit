<script setup lang="ts">
import { computed } from 'vue';
import { catalog, projectOf, standingOf } from '../catalog';
import { useProjectPick } from '../focus';
import { Badge } from '@/components/ui/badge';
import Icon from './Icon.vue';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';

// The one control that narrows a tab's views of the work to one project, in the top bar on every page (ADR-0144; focus.ts):
// a pick narrows this tab and is what a view the owner opens fresh starts on. A menu of every project, or all of them; the
// button names the one picked while one is. An archived project is offered to no one, so it is listed only while picked.
// Narrowing never hides what waits for him: the button counts the chains that need him outside the tab's project (in another, or in none), and each
// project in the menu counts its own (the board's column that waits for him, each chain's project as the server names it).
// With no project defined and none picked, nothing shows.
defineProps<{ workspace?: boolean }>();
const project = useProjectPick();
const needing = computed(() => catalog.board?.columns.find((c) => c.key === 'needs')?.chains ?? []);
const needsIn = (id: string) => needing.value.filter((c) => standingOf(c).project === id).length;
const needsElsewhere = computed(() => (project.value ? needing.value.filter((c) => standingOf(c).project !== project.value).length : 0));
const offered = computed(() => catalog.projects.filter((p) => p.status === 'active' || p.id === project.value));
const picked = computed(() => projectOf(project.value));
// A project deleted while picked is no longer listed: it shows as its id.
const name = computed(() => picked.value?.name ?? project.value);
const pick = (v: unknown) => (project.value = v === '*' ? '' : String(v));
</script>

<template>
  <DropdownMenu v-if="workspace || catalog.projects.length || project">
    <DropdownMenuTrigger as-child>
      <Button class="min-w-0" :class="workspace ? 'h-9 flex-1 justify-start gap-2 px-2 text-left' : 'flex-none'" :variant="workspace ? 'ghost' : project ? 'secondary' : 'outline'" size="sm" :aria-label="[`Project: ${project ? name : 'all'}`, needsElsewhere ? `${needsElsewhere} need you outside it` : ''].filter(Boolean).join(', ')" data-project-filter>
        <template v-if="workspace"><span class="grid size-5 shrink-0 place-items-center rounded-sm bg-blue-bg text-xs font-semibold text-blue-text" aria-hidden="true">R</span><span class="min-w-0 flex-1 truncate">{{ project ? name : 'All projects' }}</span><Icon name="chevron-down" :size="12" /></template><template v-else><Icon name="project" :size="13" /><span v-if="project" class="max-w-32 truncate">{{ name }}</span></template><Badge v-if="needsElsewhere" size="count" variant="needs" data-needs-elsewhere>{{ needsElsewhere }}</Badge>
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent :align="workspace ? 'start' : 'end'" class="w-72">
      <DropdownMenuLabel inset>Project</DropdownMenuLabel>
      <DropdownMenuRadioGroup :model-value="project || '*'" @update:model-value="pick">
        <DropdownMenuRadioItem value="*">All projects<Badge v-if="needing.length" size="count" variant="needs" class="ml-auto" :aria-label="`${needing.length} need you`">{{ needing.length }}</Badge></DropdownMenuRadioItem>
        <DropdownMenuSeparator />
        <DropdownMenuRadioItem v-for="p in offered" :key="p.id" :value="p.id" :data-project="p.id">
          <span class="min-w-0 [overflow-wrap:anywhere]">{{ p.name }}</span><span v-if="p.status === 'archived'" class="ml-auto text-muted-foreground">archived</span><Badge v-else-if="needsIn(p.id)" size="count" variant="needs" class="ml-auto" :aria-label="`${needsIn(p.id)} need you`" :data-needs="p.id">{{ needsIn(p.id) }}</Badge>
        </DropdownMenuRadioItem>
        <DropdownMenuRadioItem v-if="project && !picked" :value="project">
          <span class="min-w-0 truncate">{{ project }}</span><span class="ml-auto text-muted-foreground">not listed</span>
        </DropdownMenuRadioItem>
      </DropdownMenuRadioGroup>
    </DropdownMenuContent>
  </DropdownMenu>
</template>

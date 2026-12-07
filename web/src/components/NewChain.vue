<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import Icon from './Icon.vue';
import { projectOf } from '../catalog';
import { onComposerKey } from '../composerKeys';
import { defaultTab, useWhere } from '../nav';
import { oneOf } from '../core/client';
import type { NewWorkComposer } from '../core/generated/replica/types.generated';
import { ask, useModel } from '../replica';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Textarea } from '@/components/ui/textarea';

// Rust owns the current draft and the saved revision that Start consumes.
const emit = defineEmits<{ close: [] }>();
const router = useRouter();
const where = useWhere();
const model = useModel<NewWorkComposer>({ model: 'newWorkDraft' });
const composer = computed(() => oneOf(model));
const projectId = computed(() => composer.value?.draft.project);
const editor = ref<InstanceType<typeof Textarea>>();
const intent = computed(() => composer.value?.draft.intent ?? '');
const write = (intent: string, project?: string) => ask({ ask: 'writeNewWork', intent, project: project ?? null });
function writeIntent(event: Event) {
  if (!(event instanceof InputEvent && event.isComposing)) write((event.target as HTMLTextAreaElement).value, projectId.value);
}
const removeProject = () => write((editor.value?.$el as HTMLTextAreaElement | undefined)?.value ?? intent.value);
onMounted(() => ask({ ask: 'openNewWork', project: where.value.projectId ?? null }));
const start = () => ask({ ask: 'startNewWork' });
const retry = () => ask({ ask: 'retryNewWork' });
const reload = () => ask({ ask: 'reloadNewWork' });
watch(() => composer.value?.startedChain, async (chain) => {
  if (!chain) return;
  const failure = await router.push({ name: 'chain', params: { id: chain, tab: defaultTab } });
  if (!failure) ask({ ask: 'newWorkStartedSeen', chain });
}, { immediate: true });
// Esc belongs to the dialog, which closes on it: the box has nothing more to do.
const stay = () => {};
</script>

<template>
  <Dialog :open="true" @update:open="(open) => !open && emit('close')">
    <DialogContent class="sm:max-w-xl">
      <DialogHeader>
        <DialogTitle>New work</DialogTitle>
        <DialogDescription>Say what you want done. It starts at once and its Chair titles it; the chain works on its own and lands its changes once its judges approve them.</DialogDescription>
      </DialogHeader>
      <form class="grid gap-2.5" @submit.prevent="start">
        <Textarea ref="editor" :model-value="intent" @input="writeIntent" :readonly="!composer || composer.starting" autofocus class="max-h-[50vh] min-h-32 resize-y" aria-label="What you want done"
          placeholder="Example: Find the root cause of the empty body {} bug in the overview handler of customerfns, fix it, review it and verify."
          @keydown="onComposerKey($event, start, stay)" />
        <div class="flex min-h-7 flex-wrap items-center gap-2 text-xs text-mut">
          <template v-if="projectId">
            <span>On</span>
            <Badge variant="quiet" data-new-project><Icon name="project" :size="11" />{{ projectOf(projectId)?.name ?? projectId }}</Badge>
            <Button type="button" variant="ghost" size="xs" :aria-label="`Not on ${projectOf(projectId)?.name ?? projectId}: its Chair chooses`" data-off-project :disabled="composer?.starting" @click="removeProject"><Icon name="x" :size="11" /></Button>
          </template>
          <span role="status">{{ !composer ? 'Loading draft…' : composer.saving && !composer.error ? 'Saving draft…' : 'Enter starts · Shift+Enter for a new line' }}</span>
          <Button type="submit" size="sm" class="ml-auto" :disabled="!composer?.canStart">{{ composer?.starting ? 'Starting…' : 'Start' }}</Button>
        </div>
        <div v-if="composer?.error" class="flex flex-wrap items-center gap-2 text-sm">
          <p role="alert" class="text-red-text">{{ composer.error }}</p>
          <Button v-if="composer.canRetry" type="button" variant="outline" size="sm" @click="retry">Try again</Button>
          <Button v-if="composer.canReload" type="button" variant="ghost" size="sm" @click="reload">Discard edits and load saved draft</Button>
        </div>
      </form>
    </DialogContent>
  </Dialog>
</template>

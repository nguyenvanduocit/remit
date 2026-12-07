<script setup lang="ts">
import { computed, ref } from 'vue';
import { useAct } from '../act';
import type { AssistantView, Conversation } from '../core/generated/types.generated';
import { useAssistant } from '../nav';
import Icon from './Icon.vue';
import LiveDot from './LiveDot.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';

// Which of the owner's conversations with the Assistant the panel shows (ADR-0145), in the title of its column: a menu of
// those open, its main one first, each marked as the server stands it (at work, or how many wait on him in it), and a new
// one to open beside them, which his first message names. A pick is this tab's (?assistantCard=, useAssistant).
const props = defineProps<{ view: AssistantView; shown: Conversation }>();
const act = useAct();
const { pick } = useAssistant();
const opening = ref(false);
const nameOf = (c: Conversation) => (c.card.id === props.view.assistant.cardId ? 'Assistant' : c.card.name);
const elsewhere = computed(() => props.view.conversations.filter((c) => c.card.id !== props.shown.card.id && c.agent.waiting.length).length);

async function open() {
  if (opening.value) return;
  opening.value = true;
  try {
    const card = await act('assistantConversationStart', []);
    if (card) pick(card.id);
  } finally {
    opening.value = false;
  }
}
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" size="sm" class="min-w-0 max-w-full shrink px-1.5" :aria-label="[`Conversation: ${nameOf(shown)}`, elsewhere ? `${elsewhere} ${elsewhere === 1 ? 'needs' : 'need'} you in another conversation` : ''].filter(Boolean).join(', ')" data-conversations>
        <h2 class="min-w-0 truncate text-panel-title font-[650]">{{ nameOf(shown) }}</h2>
        <Badge v-if="elsewhere" size="count" variant="needs" data-needs-elsewhere>{{ elsewhere }}</Badge>
        <Icon name="chevron-down" :size="12" class="flex-none text-mut" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="start" class="w-80">
      <DropdownMenuLabel inset>Conversations</DropdownMenuLabel>
      <DropdownMenuRadioGroup :model-value="shown.card.id" @update:model-value="pick(String($event))">
        <DropdownMenuRadioItem v-for="c in view.conversations" :key="c.card.id" :value="c.card.id" :data-conversation="c.card.id">
          <span class="min-w-0 truncate">{{ nameOf(c) }}</span>
          <span class="ml-auto flex flex-none items-center gap-1.5">
            <span v-if="c.agent.tone === 'running'" class="flex items-center text-text2"><LiveDot live /><span class="sr-only">{{ c.agent.label }}</span></span>
            <Badge v-if="c.agent.waiting.length" size="count" variant="needs" :aria-label="`${c.agent.waiting.length} need you`">{{ c.agent.waiting.length }}</Badge>
          </span>
        </DropdownMenuRadioItem>
      </DropdownMenuRadioGroup>
      <DropdownMenuSeparator />
      <DropdownMenuItem :disabled="opening" data-conversation-new @select="open()"><Icon name="plus" :size="13" /> New conversation</DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>

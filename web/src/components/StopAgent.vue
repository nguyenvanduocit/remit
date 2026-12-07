<script setup lang="ts">
import { ref } from 'vue';
import { useAct } from '../act';
import { session } from '../session';
import { Button } from '@/components/ui/button';
import Icon from './Icon.vue';
import ReasonDialog from './ReasonDialog.vue';
import Tip from './Tip.vue';

const props = defineProps<{ cardId: string; name: string; reason: string; variant?: 'outline' | 'ghost' | 'destructive' }>();
const act = useAct();
const confirming = ref(false);
const stopping = ref(false);
async function stop(why: string) {
  stopping.value = true;
  if (await act('cardStop', [props.cardId, why], 'Agent stopped')) confirming.value = false;
  stopping.value = false;
}
</script>

<template>
  <Tip v-if="reason" :text="session.blocked ?? reason">
    <Button :variant="variant ?? 'outline'" size="sm" :aria-disabled="!!session.blocked" :aria-label="`Stop ${name}`" class="aria-disabled:cursor-not-allowed aria-disabled:opacity-50" @click="!session.blocked && (confirming = true)">
      <Icon name="stop" :size="12" />Stop agent…
    </Button>
  </Tip>
  <ReasonDialog v-model:open="confirming" :title="`Stop ${name}?`" :description="reason" verb="Stop agent" busy="Stopping…" :running="stopping" @confirm="stop" />
</template>

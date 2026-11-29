// What a page starts in the Assistant's box for the owner to finish and send (New client key, a page with nothing
// on it yet): the words are put in the box of the conversation this tab shows as its draft, and the Assistant opens over
// the page.
import { assistant, conversationOf } from './assistant';
import { prefill } from './drafts';
import { useAssistant } from './nav';

export function useSayToAssistant(): (words: string) => void {
  const { show, conversation } = useAssistant();
  return (words) => {
    const v = assistant.view;
    const c = v && conversationOf(v, conversation.value);
    if (v && c) prefill({ home: v.assistant.id, cardId: c.card.id }, words);
    show();
  };
}

import type { NewWorkDraft } from '../src/core/generated/types.generated';

export const NEW_WORK_PATH = '/__verify/new-work';
export const emptyNewWork = (rev = 0): NewWorkDraft => ({ id: '', intent: '', rev });
export type DraftEdit = { kind: 'save'; draft: NewWorkDraft } | { kind: 'start'; rev: number };

export function fakeNewWork(params: URLSearchParams, push: (draft: NewWorkDraft) => void) {
  const key = params.get('draftCase') || crypto.randomUUID();
  const query = new URLSearchParams({ key });
  if (params.has('draftSlow')) query.set('slow', '1');
  const updates = new BroadcastChannel(`verify.new-work.${key}`);
  updates.onmessage = ({ data }: MessageEvent<NewWorkDraft>) => push(data);
  const tell = (draft: NewWorkDraft) => {
    push(draft);
    updates.postMessage(draft);
  };
  async function request(edit?: DraftEdit): Promise<NewWorkDraft> {
    const response = await fetch(`${NEW_WORK_PATH}?${query}`, edit ? { method: 'POST', body: JSON.stringify(edit) } : undefined);
    if (!response.ok) throw await response.json();
    return await response.json();
  }
  return {
    get: () => request(),
    save: async (draft: NewWorkDraft) => {
      const saved = await request({ kind: 'save', draft });
      tell(saved);
      return saved;
    },
    start: async (rev: number) => {
      const consumed = await request({ kind: 'start', rev });
      tell(emptyNewWork(rev + 1));
      return consumed;
    },
  };
}

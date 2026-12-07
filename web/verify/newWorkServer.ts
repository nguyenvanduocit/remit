import type { Plugin } from 'vite';
import { randomUUID } from 'node:crypto';
import { setTimeout } from 'node:timers/promises';
import type { NewWorkDraft } from '../src/core/generated/types.generated';

import { NEW_WORK_PATH, emptyNewWork, type DraftEdit } from './newWorkFixture';

// Verify only. A server-side seed lets reload and a second tab read the saved revision.
export function newWorkServer(): Plugin {
  const drafts = new Map<string, NewWorkDraft>();
  return {
    name: 'verify-new-work',
    configureServer(server) {
      server.middlewares.use(NEW_WORK_PATH, async (request, response) => {
        const query = new URL(request.url ?? '/', 'http://fixture').searchParams;
        const key = query.get('key');
        const send = (status: number, result: NewWorkDraft | { code: string; message: string }) => {
          response.writeHead(status, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' });
          response.end(JSON.stringify(result));
        };
        if (!key) return send(400, { code: 'FAILED', message: 'Missing fixture key' });
        if (request.method === 'GET') return send(200, drafts.get(key) ?? emptyNewWork());
        try {
          let body = '';
          for await (const chunk of request) body += chunk;
          const edit = JSON.parse(body) as DraftEdit;
          if (edit.kind === 'save' && query.has('slow')) await setTimeout(1_200);
          const held = drafts.get(key) ?? emptyNewWork();
          const rev = edit.kind === 'save' ? edit.draft.rev : edit.rev;
          if (rev !== held.rev || (edit.kind === 'start' && !held.intent.trim())) {
            return send(409, { code: 'CONFLICT', message: 'The saved New work draft changed. Load it before trying again.' });
          }
          if (edit.kind === 'start') {
            drafts.set(key, emptyNewWork(rev + 1));
            return send(200, held);
          }
          const saved = { ...edit.draft, id: held.id || randomUUID(), rev: rev + 1 };
          drafts.set(key, saved);
          send(200, saved);
        } catch {
          send(400, { code: 'FAILED', message: 'Invalid New work fixture request' });
        }
      });
    },
  };
}

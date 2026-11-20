import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createWorkboard } from '../lib/app.mjs';

export const THREAD = '00000000-0000-4000-8000-000000000001';

export async function fixture(t, options = {}) {
  const root = await mkdtemp(join(tmpdir(), 'dnd-workboard-'));
  const app = createWorkboard({ root, ...options });
  t.after(async () => {
    await app.agent.running;
    if (app.server.listening) await new Promise((done) => app.server.close(done));
    await rm(root, { recursive: true, force: true });
  });
  return { ...app, root };
}

export async function listen(app) {
  await new Promise((done) => app.server.listen(0, '127.0.0.1', done));
  const base = `http://127.0.0.1:${app.server.address().port}`;
  return async (path, { method = 'GET', body, token = 'test-token' } = {}) => {
    const response = await fetch(base + path, {
      method,
      headers: {
        'content-type': 'application/json',
        ...(token ? { authorization: `Bearer ${token}` } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return { status: response.status, body: await response.json() };
  };
}

export const QUESTION = {
  title: 'Граница модуля',
  description: 'Выбрать направление следующего среза.',
  options: [
    { id: 'core', label: 'Ядро', description: 'Начать с правил.', recommended: true },
    { id: 'ui', label: 'Интерфейс', description: 'Начать с представлений.' },
  ],
};

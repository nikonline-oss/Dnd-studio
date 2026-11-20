import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, symlink, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fixture, listen, QUESTION, THREAD } from './helpers.mjs';

test('authenticated HTTP question → answer → Codex → resolution; retries are idempotent', async (t) => {
  const sent = [];
  const app = await fixture(t, {
    token: 'test-token',
    send: async (value) => {
      sent.push(value);
    },
  });
  await app.agent.connect(THREAD);
  const request = await listen(app);
  assert.equal((await request('/api/health', { token: '' })).status, 200);
  assert.equal((await request('/api/notifications', { token: '' })).status, 401);
  const created = await request('/api/notifications', { method: 'POST', body: QUESTION });
  assert.equal(created.status, 201);
  const id = created.body.id;
  const replies = await Promise.all(
    [0, 1].map(() =>
      request(`/api/notifications/${id}/answer`, {
        method: 'POST',
        body: { optionId: 'core', text: 'По согласованному плану' },
      }),
    ),
  );
  assert.deepEqual(
    replies.map((r) => r.status),
    [200, 200],
  );
  await app.agent.running;
  assert.equal(sent.length, 1);
  assert.equal((await request(`/api/notifications/${id}`)).body.delivery.state, 'queued');
  assert.equal(
    (await request(`/api/notifications/${id}/answer`, { method: 'POST', body: { optionId: 'ui' } }))
      .status,
    409,
  );
  const resolved = await request(`/api/notifications/${id}/resolve`, {
    method: 'POST',
    body: { note: 'Принято' },
  });
  assert.equal(resolved.body.status, 'resolved');
  assert.equal((await request('/api/notifications', { method: 'PATCH' })).status, 405);
  assert.equal((await request('/api/notifications', { method: 'POST', body: null })).status, 400);
});

test('task create, atomic check/append, move and delete remain compatible', async (t) => {
  const app = await fixture(t, { token: 'test-token' });
  const request = await listen(app);
  const created = await request('/api/tasks', {
    method: 'POST',
    body: { title: 'Модуль', column: 'doing' },
  });
  const id = created.body.id;
  await Promise.all([
    request(`/api/tasks/${id}/check`, { method: 'POST', body: { label: 'Тест', state: 'pass' } }),
    request(`/api/tasks/${id}/append`, { method: 'POST', body: { note: 'Контекст' } }),
  ]);
  const moved = await request(`/api/tasks/${id}`, { method: 'PATCH', body: { column: 'verify' } });
  assert.equal(moved.body.checks.length, 1);
  assert.equal(moved.body.description, 'Контекст');
  assert.equal(moved.body.column, 'verify');
  assert.equal((await request('/api/tasks')).body.columns.length, 4);
  assert.equal((await request(`/api/tasks/${id}`, { method: 'DELETE' })).status, 200);
  assert.equal((await request('/api/tasks')).body.tasks.length, 0);
});

test('repository viewer refuses runtime configuration, traversal and escaping symlinks', async (t) => {
  const app = await fixture(t, { token: 'test-token' });
  await mkdir(join(app.root, 'docs'), { recursive: true });
  await writeFile(join(app.root, 'docs/hello.md'), '# Привет');
  await symlink('/etc/hostname', join(app.root, 'docs/outside.md'));
  const request = await listen(app);
  assert.equal((await request('/api/file?path=docs/hello.md')).body.text, '# Привет');
  for (const path of ['../etc/hostname', '.workboard/agent.json', 'docs/outside.md']) {
    assert.equal((await request(`/api/file?path=${encodeURIComponent(path)}`)).status, 403);
  }
});

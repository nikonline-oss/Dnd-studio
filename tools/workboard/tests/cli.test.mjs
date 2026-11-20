import test from 'node:test';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { fixture, listen, QUESTION } from './helpers.mjs';

const exec = promisify(execFile);
const cli = fileURLToPath(new URL('../cli.mjs', import.meta.url));

test('CLI uses authenticated task API; concurrent checks/notes retain unrelated fields', async (t) => {
  const app = await fixture(t, { token: 'test-token' });
  await listen(app);
  const env = {
    ...process.env,
    WORKBOARD_URL: `http://127.0.0.1:${app.server.address().port}`,
    WORKBOARD_TOKEN: 'test-token',
  };
  const run = (...args) => exec(process.execPath, [cli, ...args], { env });
  await run('add', 'doing', 'CLI тест', 'Описание');
  const task = (await app.tasks.list()).tasks[0];
  await Promise.all([
    run('check', task.id, 'pass', 'HTTP', 'Проверено'),
    run('append', task.id, 'Дополнение'),
  ]);
  await run('move', task.id, 'verify');
  const saved = (await app.tasks.list()).tasks[0];
  assert.equal(saved.column, 'verify');
  assert.equal(saved.description, 'Описание\n\nДополнение');
  assert.equal(saved.checks[0].state, 'pass');
  await assert.rejects(
    exec(process.execPath, [cli, 'move', task.id, 'done'], {
      env: { ...env, WORKBOARD_TOKEN: 'wrong' },
    }),
  );
  assert.equal((await app.tasks.list()).tasks[0].column, 'verify');
});

test('CLI reads and resolves owner answers through the notification API', async (t) => {
  const app = await fixture(t, { token: 'test-token' });
  await listen(app);
  const question = await app.notifications.create(QUESTION);
  await app.notifications.answer(question.id, { optionId: 'core', text: 'Проверка' });
  const env = {
    ...process.env,
    WORKBOARD_URL: `http://127.0.0.1:${app.server.address().port}`,
    WORKBOARD_TOKEN: 'test-token',
  };
  const shown = await exec(process.execPath, [cli, 'notify', 'show', question.id], { env });
  assert.equal(JSON.parse(shown.stdout).answer.text, 'Проверка');
  await exec(process.execPath, [cli, 'notify', 'resolve', question.id, 'Принято в работу'], {
    env,
  });
  assert.equal((await app.notifications.get(question.id)).status, 'resolved');
});

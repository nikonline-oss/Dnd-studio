import test from 'node:test';
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { TaskStore } from '../lib/tasks.mjs';
import { fixture } from './helpers.mjs';

test('separate store instances preserve concurrent creates and checks on the same file', async (t) => {
  const app = await fixture(t);
  const stores = [app.tasks, new TaskStore(app.root)];
  await Promise.all(
    Array.from({ length: 24 }, (_, i) => stores[i % 2].create({ title: `Задача ${i}` })),
  );
  const tasks = (await app.tasks.list()).tasks;
  assert.equal(tasks.length, 24);
  assert.equal(new Set(tasks.map((task) => task.id)).size, 24);
  await Promise.all(
    Array.from({ length: 12 }, (_, i) =>
      stores[i % 2].check(tasks[0].id, {
        label: `Проверка ${i}`,
        state: 'pass',
        note: 'Проверено',
      }),
    ),
  );
  const task = (await app.tasks.list()).tasks.find((entry) => entry.id === tasks[0].id);
  assert.equal(task.checks.length, 12);
  await app.tasks.check(task.id, { label: 'Проверка 0', state: 'fail', note: 'Обновлено' });
  assert.equal(
    (await app.tasks.list()).tasks.find((entry) => entry.id === task.id).checks.length,
    12,
  );
});

test('invalid task edits are rejected without changing the saved board', async (t) => {
  const app = await fixture(t);
  const task = await app.tasks.create({ title: 'Сохранить', column: 'doing' });
  for (const edit of [
    { title: '' },
    { column: 'elsewhere' },
    { files: {} },
    { priority: 'urgent' },
    { checks: [null] },
  ]) {
    await assert.rejects(app.tasks.update(task.id, edit), { status: 400 });
  }
  assert.equal((await app.tasks.list()).tasks[0].title, 'Сохранить');
  assert.equal((await app.tasks.list()).tasks[0].column, 'doing');
});

test('a corrupt board is reported rather than replaced by an empty one', async (t) => {
  const app = await fixture(t);
  await app.tasks.create({ title: 'Первая' });
  await writeFile(join(app.root, 'docs/workboard/tasks.json'), '{broken');
  await assert.rejects(app.tasks.create({ title: 'Вторая' }), SyntaxError);
  await assert.rejects(app.tasks.list(), SyntaxError);
});

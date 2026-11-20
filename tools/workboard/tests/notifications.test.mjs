import test from 'node:test';
import assert from 'node:assert/strict';
import { NotificationStore } from '../lib/notifications.mjs';
import { AgentBridge } from '../lib/agent.mjs';
import { fixture, QUESTION, THREAD } from './helpers.mjs';

test('an option, comment and immutable answer survive reopening the store', async (t) => {
  const { notifications, root } = await fixture(t);
  const question = await notifications.create(QUESTION);
  await assert.rejects(notifications.answer(question.id, {}), { status: 400 });
  await assert.rejects(notifications.answer(question.id, { optionId: 'unknown' }), { status: 400 });
  await notifications.answer(question.id, { optionId: 'core', text: 'Сначала контракты' });
  const reopened = new NotificationStore(root);
  const saved = await reopened.get(question.id);
  assert.equal(saved.status, 'answered');
  assert.equal(saved.answer.text, 'Сначала контракты');
  assert.equal(saved.answer.optionId, 'core');
  await assert.rejects(reopened.answer(question.id, { optionId: 'ui' }), { status: 409 });
});

test('free-form questions, notices and resolutions follow distinct lifecycles', async (t) => {
  const { notifications } = await fixture(t);
  const question = await notifications.create({ title: 'Как назвать модуль?' });
  await assert.rejects(notifications.resolve(question.id, 'Рано'), { status: 409 });
  await notifications.answer(question.id, { text: 'repository' });
  const resolved = await notifications.resolve(question.id, 'Применено: repository.mjs');
  assert.equal(resolved.status, 'resolved');
  assert.equal(resolved.resolution.note, 'Применено: repository.mjs');
  const notice = await notifications.create({ title: 'Проверка завершена', kind: 'notice' });
  await assert.rejects(notifications.answer(notice.id, { text: 'Да' }), { status: 400 });
  assert.equal((await notifications.resolve(notice.id, 'Прочитано')).status, 'resolved');
});

test('duplicate answer and dispatch do not wake Codex twice', async (t) => {
  const delivered = [];
  const app = await fixture(t, {
    send: async (value) => {
      delivered.push(value);
    },
  });
  await app.agent.connect(THREAD);
  const question = await app.notifications.create(QUESTION);
  await Promise.all([
    app.notifications.answer(question.id, { optionId: 'core' }),
    app.notifications.answer(question.id, { optionId: 'core' }),
  ]);
  await Promise.all([app.agent.dispatch(), app.agent.dispatch()]);
  await app.agent.dispatch();
  assert.equal(delivered.length, 1);
  assert.equal(delivered[0].threadId, THREAD);
  assert.equal(delivered[0].notification.answer.optionId, 'core');
  assert.equal((await app.notifications.get(question.id)).delivery.state, 'queued');
  await assert.rejects(app.notifications.retry(question.id), { status: 409 });
});

test('delivery errors retain the answer and an explicit retry succeeds', async (t) => {
  let fail = true;
  const app = await fixture(t, {
    send: async () => {
      if (fail) throw new Error('Codex недоступен');
    },
  });
  await app.agent.connect(THREAD);
  const question = await app.notifications.create(QUESTION);
  await app.notifications.answer(question.id, { text: 'Мой вариант' });
  await app.agent.dispatch();
  let saved = await app.notifications.get(question.id);
  assert.equal(saved.delivery.state, 'failed');
  assert.equal(saved.answer.text, 'Мой вариант');
  fail = false;
  await app.notifications.retry(question.id);
  await app.agent.dispatch();
  saved = await app.notifications.get(question.id);
  assert.equal(saved.delivery.state, 'queued');
  assert.equal(saved.delivery.attempts, 2);
});

test('restart resumes unsent answers and exposes ambiguous deliveries without resending', async (t) => {
  let deliveries = 0;
  const app = await fixture(t, {
    send: async () => {
      deliveries++;
    },
  });
  const first = await app.notifications.create(QUESTION);
  await app.notifications.answer(first.id, { optionId: 'ui' });
  await app.agent.dispatch();
  assert.equal((await app.notifications.get(first.id)).delivery.state, 'unavailable');
  await app.agent.connect(THREAD);
  await app.notifications.retry(first.id);
  const second = await app.notifications.create(QUESTION);
  await app.notifications.answer(second.id, { optionId: 'core' });
  await app.notifications.claim(second.id);
  await app.notifications.recover();
  const restarted = new AgentBridge(app.root, app.notifications, {
    send: async () => {
      deliveries++;
    },
  });
  await restarted.dispatch();
  assert.equal(deliveries, 1);
  assert.equal((await app.notifications.get(first.id)).delivery.state, 'queued');
  assert.equal((await app.notifications.get(second.id)).delivery.state, 'uncertain');
});

test('malformed options never create a partially valid question', async (t) => {
  const app = await fixture(t);
  for (const options of [
    [null],
    [{ id: '<bad>', label: 'x' }],
    [
      { id: 'same', label: 'a' },
      { id: 'same', label: 'b' },
    ],
  ]) {
    await assert.rejects(app.notifications.create({ title: 'Вопрос', options }), { status: 400 });
  }
  assert.deepEqual((await app.notifications.list()).notifications, []);
});

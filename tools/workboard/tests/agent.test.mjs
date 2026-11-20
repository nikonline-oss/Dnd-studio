import test from 'node:test';
import assert from 'node:assert/strict';
import { queueCodex } from '../lib/agent.mjs';
import { THREAD } from './helpers.mjs';

test('Codex delivery uses existing thread, fixed arguments and no shell/model overrides', async () => {
  const request = { root: '/tmp/workboard', threadId: THREAD, notification: { id: 'n-123' } };
  await queueCodex(request, async (_executable, args, options) => {
    assert.equal(args[0], 'queue');
    assert.equal(args[args.indexOf('--thread') + 1], THREAD);
    assert.ok(args.includes('--resume'));
    assert.equal(args[args.indexOf('--cd') + 1], request.root);
    assert.match(args[args.indexOf('--message') + 1], /notify show n-123/);
    assert.ok(!args.includes('--model'));
    assert.ok(!options.shell);
    return { stdout: 'Message queued', stderr: '' };
  });
});

test('exit zero with a failed resume warning is not treated as successful continuation', async () => {
  const request = { root: '/tmp/workboard', threadId: THREAD, notification: { id: 'n-123' } };
  await assert.rejects(
    queueCodex(request, async () => ({
      stdout: 'Message queued',
      stderr: 'Warning: failed to resume thread: daemon unavailable',
    })),
    /не подтвердил продолжение/,
  );
});

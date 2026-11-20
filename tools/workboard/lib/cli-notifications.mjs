import { readFile } from 'node:fs/promises';
import { setTimeout as delay } from 'node:timers/promises';
import { request } from './client.mjs';

/** JSON input files preserve long descriptions/newlines/options without shell interpolation. */
export async function notificationCommand(args, notifications, agent) {
  const [action = 'list', id, ...rest] = args;
  let result;
  if (action === 'list') {
    result = await request('/api/notifications', { local: () => notifications.list() });
    if (id) result.notifications = result.notifications.filter((n) => n.status === id);
  } else if (action === 'show') {
    if (!id) throw new Error('notify show needs an id');
    result = await request(`/api/notifications/${id}`, { local: () => notifications.get(id) });
  } else if (action === 'ask' || action === 'notice') {
    if (!id) throw new Error('notify ask/notice needs a JSON file (or - for stdin)');
    const source = id === '-' ? await readFile('/dev/stdin', 'utf8') : await readFile(id, 'utf8');
    const input = { ...JSON.parse(source), kind: action === 'ask' ? 'question' : 'notice' };
    result = await request('/api/notifications', {
      method: 'POST',
      body: input,
      local: () => notifications.create(input),
    });
  } else if (action === 'resolve' || action === 'retry') {
    if (!id) throw new Error(`notify ${action} needs an id`);
    const input = { note: rest.join(' ') };
    result = await request(`/api/notifications/${id}/${action}`, {
      method: 'POST',
      body: input,
      local: async () => {
        const item =
          action === 'resolve'
            ? await notifications.resolve(id, input.note)
            : await notifications.retry(id);
        if (action === 'retry') await agent.dispatch();
        return item;
      },
    });
  } else if (action === 'wait') {
    const seconds = Number(id ?? 45);
    if (!Number.isFinite(seconds) || seconds < 1 || seconds > 60)
      throw new Error('wait timeout must be 1–60 seconds');
    const deadline = Date.now() + seconds * 1000;
    do {
      const data = await notifications.list();
      const answered = data.notifications.filter((n) => n.status === 'answered');
      if (answered.length) {
        result = { notifications: answered };
        break;
      }
      await delay(1000);
    } while (Date.now() < deadline);
    result ??= { notifications: [] };
  } else
    throw new Error(
      'notify: list [status] | show <id> | ask/notice <file.json|-> | resolve <id> <note> | retry <id> | wait [seconds]',
    );
  console.log(JSON.stringify(result, null, 2));
}

export async function agentCommand(args, agent) {
  const [action = 'status', id = process.env.CODEX_THREAD_ID] = args;
  let result;
  if (action === 'connect') result = await agent.connect(id);
  else if (action === 'disconnect') result = await agent.disconnect();
  else if (action === 'status') result = await agent.status();
  else throw new Error('agent: status | connect [thread-id] | disconnect');
  console.log(JSON.stringify(result, null, 2));
}

import { request } from './client.mjs';
import { COLUMNS } from './tasks.mjs';
import { find } from './validation.mjs';

export async function taskCommand(command, args, tasks) {
  if (!['list', 'move', 'check', 'append', 'add'].includes(command)) return false;
  if (command === 'list') {
    const data = await request('/api/tasks', { local: () => tasks.list() });
    for (const column of COLUMNS) {
      if (args[0] && args[0] !== column.id) continue;
      const items = data.tasks.filter((task) => task.column === column.id);
      console.log(`\n${column.id} (${items.length})`);
      for (const task of items) {
        const checks = task.checks.length
          ? ` [${task.checks.filter((c) => c.state === 'pass').length}/${task.checks.length}]`
          : '';
        console.log(`  ${task.id}  ${task.priority.padEnd(6)} ${task.title}${checks}`);
      }
    }
    return true;
  }
  let task;
  if (command === 'add') {
    const [column = 'backlog', title, description = ''] = args;
    const input = { column, title, description };
    task = await request('/api/tasks', {
      method: 'POST',
      body: input,
      local: () => tasks.create(input),
    });
  } else {
    const data = await request('/api/tasks', { local: () => tasks.list() });
    const id = find(data.tasks, args[0] ?? '', 'task').id;
    if (command === 'move') {
      const input = { column: args[1] };
      if (!input.column) throw new Error('move needs a column');
      task = await request(`/api/tasks/${id}`, {
        method: 'PATCH',
        body: input,
        local: () => tasks.update(id, input),
      });
    } else if (command === 'check') {
      const input = { state: args[1], label: args[2], note: args[3] ?? '' };
      task = await request(`/api/tasks/${id}/check`, {
        method: 'POST',
        body: input,
        local: () => tasks.check(id, input),
      });
    } else {
      const note = args.slice(1).join(' ');
      task = await request(`/api/tasks/${id}/append`, {
        method: 'POST',
        body: { note },
        local: () => tasks.append(id, note),
      });
    }
  }
  console.log(`${task.id} ${task.column}: ${task.title}`);
  return true;
}

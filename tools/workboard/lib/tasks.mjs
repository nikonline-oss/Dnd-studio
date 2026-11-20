import { randomBytes } from 'node:crypto';
import { join } from 'node:path';
import { JsonStore } from './json-store.mjs';
import { HttpError } from './http.mjs';
import { find, list, text } from './validation.mjs';

export const COLUMNS = [
  { id: 'backlog', title: 'Бэклог', hint: 'Не начато' },
  { id: 'doing', title: 'В работе', hint: 'Пишу код' },
  { id: 'verify', title: 'Нужно проверить', hint: 'Ждёт вашей проверки' },
  { id: 'done', title: 'Готово', hint: 'Проверено' },
];

export function cleanTask(input, existing) {
  const column = input.column ?? existing?.column ?? 'backlog';
  if (!COLUMNS.some((c) => c.id === column)) throw new HttpError(400, 'unknown column');
  return {
    id: existing?.id ?? `t-${randomBytes(4).toString('hex')}`,
    title: text(input.title ?? existing?.title, 'title', 200, { required: true }),
    description: text(input.description ?? existing?.description, 'description', 8000),
    column,
    priority: input.priority ?? existing?.priority ?? 'normal',
    kind: input.kind ?? existing?.kind ?? 'task',
    files: list(input.files ?? existing?.files ?? [], 'files', 50).map((f) => text(f, 'file', 300)),
    checks: list(input.checks ?? existing?.checks ?? [], 'checks', 100).map((check) => {
      if (!check || !['pass', 'fail', 'pending'].includes(check.state)) {
        throw new HttpError(400, 'check state must be pass, fail or pending');
      }
      return {
        label: text(check.label, 'check label', 300),
        state: check.state,
        note: text(check.note, 'check note', 1000),
      };
    }),
    createdAt: existing?.createdAt ?? new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  };
}

export class TaskStore {
  constructor(root) {
    this.store = new JsonStore(join(root, 'docs/workboard/tasks.json'), { version: 1, tasks: [] });
  }

  async list() {
    return { ...(await this.store.read()), columns: COLUMNS };
  }

  async create(input) {
    return this.store.update((data) => {
      const task = this.clean(input);
      data.tasks.unshift(task);
      return task;
    });
  }

  async update(id, input) {
    return this.change(id, (task) => Object.assign(task, input));
  }

  async change(id, mutate) {
    return this.store.update((data) => {
      const task = find(data.tasks, id, 'task');
      const updated = structuredClone(task);
      mutate(updated);
      Object.assign(task, this.clean(updated, task));
      return task;
    });
  }

  async remove(id) {
    return this.store.update((data) => {
      const task = find(data.tasks, id, 'task');
      data.tasks.splice(data.tasks.indexOf(task), 1);
      return task;
    });
  }

  async check(id, input) {
    return this.change(id, (task) => {
      if (!['pass', 'fail', 'pending'].includes(input.state)) {
        throw new HttpError(400, 'check state must be pass, fail or pending');
      }
      const label = text(input.label, 'check label', 300, { required: true });
      const check = { label, state: input.state, note: text(input.note, 'check note', 1000) };
      const existing = task.checks.find((c) => c.label === label);
      if (existing) Object.assign(existing, check);
      else task.checks.push(check);
    });
  }

  async append(id, note) {
    return this.change(id, (task) => {
      const value = text(note, 'note', 8000, { required: true });
      task.description = task.description ? `${task.description}\n\n${value}` : value;
    });
  }

  clean(input, existing) {
    const task = cleanTask(input, existing);
    if (!['low', 'normal', 'high'].includes(task.priority)) {
      throw new HttpError(400, 'unknown priority');
    }
    if (!['task', 'bug', 'question'].includes(task.kind)) throw new HttpError(400, 'unknown kind');
    return task;
  }
}

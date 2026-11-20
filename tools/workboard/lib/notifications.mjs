import { randomBytes } from 'node:crypto';
import { join } from 'node:path';
import { JsonStore } from './json-store.mjs';
import { HttpError } from './http.mjs';
import { find, list, text } from './validation.mjs';

/** Questions are immutable after publication. A changed decision is a new question, so work
 * already started from an answer always refers to a stable, reviewable record. */
export class NotificationStore {
  constructor(root) {
    this.store = new JsonStore(join(root, 'docs/workboard/notifications.json'), {
      version: 1,
      notifications: [],
    });
  }

  async list() {
    return this.store.read();
  }

  async get(id) {
    return find((await this.list()).notifications, id, 'notification');
  }

  async create(input) {
    const kind = input.kind ?? 'question';
    if (!['question', 'notice'].includes(kind))
      throw new HttpError(400, 'unknown notification kind');
    const options = list(input.options ?? [], 'options', 8).map((option, index) => {
      if (typeof option === 'string') option = { label: option };
      if (!option || typeof option !== 'object') throw new HttpError(400, 'invalid option');
      const id = option.id ?? `option-${index + 1}`;
      if (typeof id !== 'string' || !/^[\w-]{1,60}$/.test(id)) {
        throw new HttpError(400, 'invalid option id');
      }
      return {
        id,
        label: text(option.label, 'option label', 200, { required: true }),
        description: text(option.description, 'option description', 1500),
        recommended: option.recommended === true,
      };
    });
    if (new Set(options.map((o) => o.id)).size !== options.length) {
      throw new HttpError(400, 'option ids must be unique');
    }
    if (kind === 'notice' && options.length) throw new HttpError(400, 'a notice has no options');
    const now = new Date().toISOString();
    const notification = {
      id: `n-${randomBytes(6).toString('hex')}`,
      kind,
      title: text(input.title, 'title', 200, { required: true }),
      description: text(input.description, 'description', 8000),
      taskId: text(input.taskId, 'task id', 100),
      options,
      status: 'pending',
      answer: null,
      resolution: null,
      delivery: { state: 'not_required', attempts: 0, error: '' },
      createdAt: now,
      updatedAt: now,
    };
    return this.store.update((data) => {
      data.notifications.unshift(notification);
      return notification;
    });
  }

  async answer(id, input) {
    return this.mutate(id, (notification) => {
      if (notification.kind !== 'question') throw new HttpError(400, 'this is not a question');
      const optionId = text(input.optionId, 'option id', 60);
      const answerText = text(input.text, 'answer', 8000);
      if (optionId && !notification.options.some((option) => option.id === optionId)) {
        throw new HttpError(400, 'unknown option');
      }
      if (!optionId && !answerText) throw new HttpError(400, 'choose an option or write an answer');
      if (notification.answer) {
        if (notification.answer.optionId === optionId && notification.answer.text === answerText) {
          return; // A double click or a retried HTTP request must not dispatch twice.
        }
        throw new HttpError(409, 'answer already recorded; ask a follow-up to change the decision');
      }
      if (notification.status !== 'pending') throw new HttpError(409, 'question is closed');
      notification.answer = { optionId, text: answerText, answeredAt: new Date().toISOString() };
      notification.status = 'answered';
      notification.delivery = { state: 'pending', attempts: 0, error: '' };
    });
  }

  async resolve(id, note) {
    return this.mutate(id, (notification) => {
      if (notification.kind === 'question' && !notification.answer) {
        throw new HttpError(409, 'cannot resolve an unanswered question');
      }
      notification.status = 'resolved';
      notification.resolution = {
        note: text(note, 'resolution', 4000),
        at: new Date().toISOString(),
      };
    });
  }

  async retry(id) {
    return this.mutate(id, (notification) => {
      if (notification.status !== 'answered' || !notification.answer) {
        throw new HttpError(409, 'no answer waiting for work');
      }
      if (!['failed', 'unavailable', 'uncertain'].includes(notification.delivery.state)) {
        throw new HttpError(409, 'answer is already queued or being delivered');
      }
      notification.delivery.state = 'pending';
      notification.delivery.error = '';
    });
  }

  async claim(id) {
    let claimed = false;
    const notification = await this.mutate(id, (item) => {
      if (item.status !== 'answered' || item.delivery.state !== 'pending') return;
      claimed = true;
      item.delivery.state = 'sending';
      item.delivery.attempts += 1;
    });
    return claimed ? notification : null;
  }

  async delivery(id, state, error = '') {
    return this.mutate(id, (notification) => {
      notification.delivery.state = state;
      notification.delivery.error = error.slice(0, 2000);
      if (state === 'queued') notification.delivery.queuedAt = new Date().toISOString();
    });
  }

  async recover() {
    // A process may have died after queueing but before recording success. Do not silently
    // send again: expose the ambiguity and let the owner explicitly retry if needed.
    return this.store.update((data) => {
      for (const notification of data.notifications) {
        if (notification.delivery.state === 'sending') {
          notification.delivery.state = 'uncertain';
          notification.delivery.error =
            'Сервер перезапущен во время передачи. Проверьте беседу перед повтором.';
        }
      }
    });
  }

  async mutate(id, change) {
    return this.store.update((data) => {
      const notification = find(data.notifications, id, 'notification');
      change(notification);
      notification.updatedAt = new Date().toISOString();
      return notification;
    });
  }
}

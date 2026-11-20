import { execFile } from 'node:child_process';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { existsSync } from 'node:fs';
import { JsonStore } from './json-store.mjs';
import { HttpError } from './http.mjs';

const run = promisify(execFile);

export class AgentBridge {
  constructor(root, notifications, { send = queueCodex } = {}) {
    this.root = root;
    this.notifications = notifications;
    this.send = send;
    this.config = new JsonStore(join(root, '.workboard/agent.json'), { version: 1, threadId: '' });
    this.running = null;
    this.again = false;
  }

  async connect(threadId) {
    if (!/^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i.test(threadId ?? '')) {
      throw new HttpError(400, 'provide a Codex thread UUID (or set CODEX_THREAD_ID)');
    }
    await this.config.update((data) => {
      data.threadId = threadId;
    });
    return this.status();
  }

  async disconnect() {
    await this.config.update((data) => {
      data.threadId = '';
    });
    return this.status();
  }

  async status() {
    const { threadId } = await this.config.read();
    return { connected: Boolean(threadId), threadId };
  }

  dispatch() {
    this.again = true;
    if (this.running) return this.running;
    this.running = this.drain().finally(() => {
      this.running = null;
    });
    return this.running;
  }

  async drain() {
    while (this.again) {
      this.again = false;
      const { notifications } = await this.notifications.list();
      for (const pending of notifications.filter(
        (n) => n.status === 'answered' && n.delivery.state === 'pending',
      )) {
        const item = await this.notifications.claim(pending.id);
        if (!item) continue;
        const { threadId } = await this.config.read();
        if (!threadId) {
          await this.notifications.delivery(
            item.id,
            'unavailable',
            'Автопродолжение не подключено. Ответ сохранён.',
          );
          continue;
        }
        try {
          await this.send({ root: this.root, threadId, notification: item });
          await this.notifications.delivery(item.id, 'queued');
        } catch (error) {
          await this.notifications.delivery(item.id, 'failed', error.message);
        }
      }
    }
  }
}

export async function queueCodex({ root, threadId, notification }, execute = run) {
  const installed = join(homedir(), '.local/bin/codex');
  const executable =
    process.env.WORKBOARD_CODEX_BIN || (existsSync(installed) ? installed : 'codex');
  const message =
    `Ответ владельца на вопрос доски DndStudio ${notification.id}. ` +
    `Прочитай его командой node tools/workboard/cli.mjs notify show ${notification.id} ` +
    `в ${root}. Продолжи согласованную работу с учётом ответа; повторная доставка этого ID ` +
    `не должна повторять уже выполненные действия. После принятия ответа отметь вопрос notify resolve с пояснением.`;
  // No shell, no model/permission overrides, no arbitrary commands from a browser answer.
  const { stdout, stderr } = await execute(
    executable,
    ['queue', '--thread', threadId, '--message', message, '--resume', '--cd', root],
    { cwd: root, timeout: 30_000, maxBuffer: 256 * 1024 },
  );
  // `queue --resume` may return 0 even if it could only save a message and failed to wake Codex.
  const output = `${stdout}\n${stderr}`;
  if (
    /warn(?:ing)?[^\n]*(?:resum|daemon|thread|connect)|(?:failed|unable|could not)[^\n]*(?:resum|daemon|connect)/i.test(
      output,
    )
  ) {
    throw new Error(
      `Сообщение могло сохраниться, но Codex не подтвердил продолжение: ${output.trim().slice(0, 1500)}`,
    );
  }
}

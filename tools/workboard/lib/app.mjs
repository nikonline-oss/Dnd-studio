import { createServer } from 'node:http';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { authorised, HttpError, json, method } from './http.mjs';
import { TaskStore } from './tasks.mjs';
import { NotificationStore } from './notifications.mjs';
import { AgentBridge } from './agent.mjs';
import { createRepository } from './repository.mjs';
import { notificationRoutes, repositoryRoutes, taskRoutes } from './routes.mjs';
import { serveStatic } from './static.mjs';

export const ROOT = fileURLToPath(new URL('../../../', import.meta.url));
const PUBLIC = fileURLToPath(new URL('../public/', import.meta.url)).replace(/\/$/, '');

/** Importable without listening: tests and the CLI share the same domain services. */
export function createWorkboard({ root = ROOT, token = '', send } = {}) {
  root = resolve(root);
  const tasks = new TaskStore(root);
  const notifications = new NotificationStore(root);
  const agent = new AgentBridge(root, notifications, { send });
  const repository = createRepository(root);

  async function route(req, res, url) {
    const path = url.pathname;
    if (path === '/api/health') {
      method(req, ['GET']);
      return json(res, 200, { ok: true, version: 2 });
    }
    if (!path.startsWith('/api/')) return serveStatic(req, res, path, PUBLIC);
    if (!authorised(req, url, token)) throw new HttpError(401, 'token required');
    if (await taskRoutes(req, res, path, tasks)) return;
    if (await notificationRoutes(req, res, path, notifications, agent)) return;
    return repositoryRoutes(req, res, url, repository);
  }

  const server = createServer((req, res) => {
    const url = new URL(req.url ?? '/', 'http://localhost');
    route(req, res, url).catch((error) => {
      if (!res.headersSent) json(res, error.status ?? 500, { error: error.message });
      else res.destroy(error);
    });
  });
  return { server, tasks, notifications, agent };
}

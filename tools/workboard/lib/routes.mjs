import { HttpError, json, method, readJson } from './http.mjs';

export async function taskRoutes(req, res, path, tasks) {
  if (path === '/api/tasks') {
    method(req, ['GET', 'POST']);
    if (req.method === 'GET') json(res, 200, await tasks.list());
    else json(res, 201, await tasks.create(await readJson(req)));
    return true;
  }
  const match = path.match(/^\/api\/tasks\/([\w-]+)(?:\/(check|append))?$/);
  if (!match) return false;
  if (match[2]) {
    method(req, ['POST']);
    const input = await readJson(req);
    json(
      res,
      200,
      match[2] === 'check'
        ? await tasks.check(match[1], input)
        : await tasks.append(match[1], input.note),
    );
    return true;
  }
  method(req, ['PATCH', 'DELETE']);
  json(
    res,
    200,
    req.method === 'PATCH'
      ? await tasks.update(match[1], await readJson(req))
      : await tasks.remove(match[1]),
  );
  return true;
}

export async function notificationRoutes(req, res, path, notifications, agent) {
  if (path === '/api/agent') {
    method(req, ['GET']);
    json(res, 200, await agent.status());
    return true;
  }
  if (path === '/api/notifications') {
    method(req, ['GET', 'POST']);
    if (req.method === 'GET') json(res, 200, await notifications.list());
    else json(res, 201, await notifications.create(await readJson(req)));
    return true;
  }
  const match = path.match(/^\/api\/notifications\/([\w-]+)(?:\/(answer|resolve|retry))?$/);
  if (!match) return false;
  const [, id, action] = match;
  if (!action) {
    method(req, ['GET']);
    json(res, 200, await notifications.get(id));
    return true;
  }
  method(req, ['POST']);
  const input = await readJson(req);
  let result;
  if (action === 'answer') result = await notifications.answer(id, input);
  else if (action === 'resolve') result = await notifications.resolve(id, input.note);
  else result = await notifications.retry(id);
  json(res, 200, result);
  if (action !== 'resolve') void agent.dispatch().catch(console.error);
  return true;
}

export async function repositoryRoutes(req, res, url, repository) {
  const operations = {
    '/api/tree': () => repository.tree(url.searchParams.get('path') ?? 'docs'),
    '/api/file': () => repository.file(url.searchParams.get('path') ?? ''),
    '/api/changes': () => repository.changes(),
    '/api/diff': () => repository.diff(url.searchParams.get('path') ?? ''),
  };
  const operation = operations[url.pathname];
  if (!operation) throw new HttpError(404, 'not found');
  method(req, ['GET']);
  json(res, 200, await operation());
}

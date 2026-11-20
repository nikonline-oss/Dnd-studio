import { readFile, realpath } from 'node:fs/promises';
import { extname, resolve, sep } from 'node:path';
import { HttpError, method } from './http.mjs';

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
};

export async function serveStatic(req, res, pathname, directory) {
  method(req, ['GET', 'HEAD']);
  const file = pathname === '/' ? 'index.html' : decodeURIComponent(pathname.slice(1));
  const path = resolve(directory, file);
  if (!path.startsWith(directory + sep)) throw new HttpError(404, 'not found');
  try {
    const actual = await realpath(path);
    if (!actual.startsWith(directory + sep)) throw new HttpError(404, 'not found');
    const body = await readFile(actual);
    res.writeHead(200, {
      'content-type': MIME[extname(actual)] ?? 'application/octet-stream',
      'content-length': body.length,
      'cache-control': 'no-cache',
      'x-content-type-options': 'nosniff',
    });
    res.end(req.method === 'HEAD' ? undefined : body);
  } catch (error) {
    if (['ENOENT', 'EISDIR'].includes(error.code)) throw new HttpError(404, 'not found');
    throw error;
  }
}

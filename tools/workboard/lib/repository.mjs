import { readFile, stat, readdir, realpath } from 'node:fs/promises';
import { execFile } from 'node:child_process';
import { normalize, relative, resolve, join, sep } from 'node:path';
import { promisify } from 'node:util';
import { HttpError } from './http.mjs';
const run = promisify(execFile);
const DENIED = [
  /(^|\/)\.git(\/|$)/,
  /(^|\/)\.workboard(\/|$)/,
  /(^|\/)node_modules(\/|$)/,
  /(^|\/)target(\/|$)/,
  /(^|\/)\.env($|\.local$|\.production$)/,
  /\.(pem|key|pkcs8|p12|lock|tmp)$/i,
  /(^|\/)id_(rsa|ed25519)/,
];

export function createRepository(ROOT) {
  function safePath(rel) {
    if (!rel || rel.includes('\0')) return null;
    const cleaned = normalize(rel).replaceAll('\\', '/');
    if (cleaned.startsWith('..') || cleaned.startsWith('/')) return null;
    if (DENIED.some((pattern) => pattern.test(cleaned))) return null;
    const full = resolve(ROOT, cleaned);
    if (full !== ROOT && !full.startsWith(ROOT + sep)) return null;
    return full;
  }

  async function tree(rel) {
    const full = safePath(rel || 'docs');
    if (!full) throw new HttpError(403, 'outside the viewable area');
    const actual = await realpath(full);
    if (actual !== ROOT && !actual.startsWith(ROOT + sep)) {
      throw new HttpError(403, 'outside the viewable area');
    }
    if (!safePath(relative(ROOT, actual) || '.'))
      throw new HttpError(403, 'outside the viewable area');
    const info = await stat(full);
    if (info.isFile())
      return [{ name: relative(ROOT, full), path: relative(ROOT, full), type: 'file' }];
    const entries = await readdir(full, { withFileTypes: true });
    const nodes = [];
    for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
      // Skip build output, dependencies and git internals; a `.env.example`-style file is fine.
      const childRel = relative(ROOT, join(full, entry.name));
      if (!safePath(childRel) || entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) {
        nodes.push({
          name: entry.name,
          path: childRel,
          type: 'dir',
          children: await tree(childRel),
        });
      } else {
        nodes.push({
          name: entry.name,
          path: childRel,
          type: 'file',
          size: (await stat(join(full, entry.name))).size,
        });
      }
    }
    return nodes;
  }

  async function git(args) {
    try {
      const { stdout } = await run('git', args, { cwd: ROOT, maxBuffer: 8 * 1024 * 1024 });
      return stdout;
    } catch (error) {
      return String(error.stdout ?? error.message);
    }
  }

  async function changes() {
    const status = await git(['status', '--porcelain=v1', '-uall']);
    const stat = await git(['diff', '--stat', 'HEAD']);
    const files = status
      .split('\n')
      .filter(Boolean)
      .map((line) => ({
        code: line.slice(0, 2).trim(),
        path: line.slice(3).trim(),
        untracked: line.startsWith('??'),
      }));
    const branch = (await git(['rev-parse', '--abbrev-ref', 'HEAD'])).trim();
    const head = (await git(['log', '-1', '--oneline'])).trim();
    return { branch, head, files, stat: stat.trim() };
  }

  async function file(rel) {
    const full = safePath(rel);
    if (!full) throw new HttpError(403, 'outside the viewable area');
    const actual = await realpath(full).catch((error) => {
      if (error.code === 'ENOENT') throw new HttpError(404, 'no such file');
      throw error;
    });
    if (actual !== ROOT && !actual.startsWith(ROOT + sep)) {
      throw new HttpError(403, 'outside the viewable area');
    }
    if (!safePath(relative(ROOT, actual))) throw new HttpError(403, 'outside the viewable area');
    return { path: rel, text: await readFile(actual, 'utf8') };
  }
  async function diff(rel) {
    if (!safePath(rel)) throw new HttpError(403, 'outside the viewable area');
    const tracked = await git(['diff', 'HEAD', '--', rel]);
    const text = tracked.trim() ? tracked : await git(['diff', '--no-index', '/dev/null', rel]);
    return { path: rel, diff: text };
  }
  return { tree, changes, file, diff };
}

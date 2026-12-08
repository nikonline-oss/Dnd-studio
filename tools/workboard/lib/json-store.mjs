import { mkdir, open, readFile, rename, unlink } from 'node:fs/promises';
import { dirname } from 'node:path';
import { randomUUID } from 'node:crypto';
import { setTimeout as delay } from 'node:timers/promises';

/** A single persistence path for the server and offline CLI. Lock the entire read/change/write,
 * not just rename: concurrent answers, checks and CLI updates must not overwrite one another. */
export class JsonStore {
  constructor(path, empty) {
    this.path = path;
    this.empty = empty;
  }

  async read() {
    try {
      return JSON.parse(await readFile(this.path, 'utf8'));
    } catch (error) {
      if (error.code === 'ENOENT') return structuredClone(this.empty);
      throw error;
    }
  }

  async update(change) {
    await mkdir(dirname(this.path), { recursive: true });
    const release = await lock(this.path);
    let tmp;
    try {
      const data = await this.read();
      const result = await change(data);
      tmp = `${this.path}.${randomUUID()}.tmp`;
      await writeJson(tmp, data);
      await rename(tmp, this.path);
      return result;
    } finally {
      if (tmp) await unlink(tmp).catch(() => {});
      await release();
    }
  }
}

async function writeJson(path, data) {
  const file = await open(path, 'wx', 0o600);
  try {
    await file.writeFile(JSON.stringify(data, null, 2) + '\n');
    await file.sync();
  } finally {
    await file.close();
  }
}

// Writers queue on a lock file. 24 concurrent creates with fsync can exceed a few seconds on a
// loaded CI machine, so the wait is generous and the poll short; a genuine crash is still
// recovered below by checking the owner's PID.
const LOCK_TIMEOUT_MS = Number(process.env.WORKBOARD_LOCK_TIMEOUT_MS ?? 30000);
const LOCK_POLL_MS = 5;

async function lock(path) {
  const lockPath = `${path}.lock`;
  const deadline = Date.now() + LOCK_TIMEOUT_MS;
  while (true) {
    try {
      const handle = await open(lockPath, 'wx', 0o600);
      await handle.writeFile(String(process.pid));
      return async () => {
        await handle.close();
        await unlink(lockPath);
      };
    } catch (error) {
      if (error.code !== 'EEXIST') throw error;
      // Recover a lock left by a crashed writer. An empty lock may still be acquiring its PID.
      try {
        const pid = Number(await readFile(lockPath, 'utf8'));
        if (Number.isInteger(pid) && pid > 0) process.kill(pid, 0);
      } catch (ownerError) {
        if (ownerError.code === 'ESRCH') await unlink(lockPath).catch(() => {});
        else if (ownerError.code !== 'ENOENT') throw ownerError;
      }
      if (Date.now() >= deadline) throw new Error(`storage busy: ${path}`);
      await delay(LOCK_POLL_MS);
    }
  }
}

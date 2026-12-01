// Cross-file locks for end-to-end specs that share one seeded database (feature 001 e2e).
// A spec that changes shared fixture data (a school's name or settings) takes a named lock for the
// time the change is visible; any spec that reads the same data takes the same lock. Locks are
// directories in the OS temp folder, per devserver port, so parallel runs on other ports do not wait.
import { mkdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** The devserver port of a base URL (the lock namespace). */
export function portOf(baseURL: string | undefined): string {
  return new URL(baseURL ?? 'http://localhost:8787').port || '80';
}

/** Runs `body` while holding the named lock for this port. */
export async function withLock<T>(port: string, name: string, body: () => Promise<T>): Promise<T> {
  const lock = join(tmpdir(), `manbitna-e2e-${name}-${port}.lock`);
  for (;;) {
    try {
      mkdirSync(lock);
      break;
    } catch {
      await new Promise((r) => setTimeout(r, 200));
    }
  }
  try {
    return await body();
  } finally {
    rmSync(lock, { recursive: true, force: true });
  }
}

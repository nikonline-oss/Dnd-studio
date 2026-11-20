#!/usr/bin/env node
// Dependency-free development tool. Domain/storage code lives in lib/; this entry point starts
// HTTP and recovers the durable answer outbox. No product/game logic belongs here.
import { createWorkboard, ROOT } from './lib/app.mjs';

const port = Number(process.env.WORKBOARD_PORT ?? 8090);
const host = process.env.WORKBOARD_HOST ?? '127.0.0.1';
const token = process.env.WORKBOARD_TOKEN ?? '';
const app = createWorkboard({ token });

await app.notifications.recover();
void app.agent.dispatch().catch(console.error);
app.server.listen(port, host, () => {
  console.log(`workboard: http://${host === '0.0.0.0' ? 'localhost' : host}:${port}`);
  console.log(`repository: ${ROOT}; API authentication: ${token ? 'token' : 'local, no token'}`);
});

for (const signal of ['SIGTERM', 'SIGINT']) {
  process.once(signal, () => {
    app.server.close(async () => {
      await app.agent.running;
      process.exit(0);
    });
  });
}

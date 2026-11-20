#!/usr/bin/env node
// Thin command router. Validation and atomic storage are shared with the HTTP server.
import { ROOT } from './lib/app.mjs';
import { TaskStore } from './lib/tasks.mjs';
import { NotificationStore } from './lib/notifications.mjs';
import { AgentBridge } from './lib/agent.mjs';
import { taskCommand } from './lib/cli-tasks.mjs';
import { notificationCommand, agentCommand } from './lib/cli-notifications.mjs';

const [command, ...args] = process.argv.slice(2);
const tasks = new TaskStore(ROOT);
const notifications = new NotificationStore(ROOT);
const agent = new AgentBridge(ROOT, notifications);
try {
  if (command === 'notify') await notificationCommand(args, notifications, agent);
  else if (command === 'agent') await agentCommand(args, agent);
  else if (!(await taskCommand(command, args, tasks))) {
    console.log(
      'usage: cli.mjs list [column] | add <column> <title> [description] | move <id> <column> | check <id> <state> <label> [note] | append <id> <text> | notify … | agent …',
    );
    process.exitCode = command ? 1 : 0;
  }
} catch (error) {
  console.error(`error: ${error.message}`);
  process.exitCode = 1;
}

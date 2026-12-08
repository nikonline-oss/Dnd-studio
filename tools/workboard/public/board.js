import { api } from './api.js';
import { el, escapeHtml, plural } from './dom.js';
import { state, KIND_LABEL, PRIO_LABEL, COLUMN_ORDER } from './state.js';
import { reviewSummary } from './review.js';

let openTask;
export function configureBoard(onOpen) {
  openTask = onOpen;
}

function checksSummary(task) {
  const pass = task.checks.filter((check) => check.state === 'pass').length;
  const fail = task.checks.filter((check) => check.state === 'fail').length;
  const total = task.checks.length;
  if (total === 0) return { text: '', state: '' };
  const state = fail > 0 ? 'fail' : pass === total ? 'pass' : 'mixed';
  const mark = fail > 0 ? '✗' : pass === total ? '✓' : '•';
  return { text: `${mark} ${pass}/${total}`, state };
}

function matches(task) {
  if (!state.filter) return true;
  const needle = state.filter.toLowerCase();
  return (
    task.title.toLowerCase().includes(needle) ||
    task.description.toLowerCase().includes(needle) ||
    task.files.some((file) => file.toLowerCase().includes(needle))
  );
}

export function renderBoard() {
  const board = el('board');
  board.innerHTML = '';
  // Acceptance is independent of the column: only the owner closes a task (reviewSummary).
  const reviewed = state.tasks
    .filter((task) => task.column === 'verify')
    .map((task) => reviewSummary(task));
  el('review-overview').innerHTML = `<strong>Приёмка</strong>${[
    ['pass', 'Можно принять'],
    ['fail', 'Есть ошибки'],
    ['pending', 'Нужна проверка'],
  ]
    .map(
      ([kind, label]) =>
        `<span class="review-verdict" data-state="${kind}">${label}: ${reviewed.filter((result) => result.state === kind).length}</span>`,
    )
    .join('')}<span class="muted">Обновляется автоматически</span>`;
  for (const id of COLUMN_ORDER) {
    const column = state.columns.find((c) => c.id === id);
    if (!column) continue;
    const tasks = state.tasks.filter((task) => task.column === id && matches(task));
    const node = document.createElement('section');
    node.className = 'column';
    node.dataset.column = id;
    node.innerHTML = `
      <header class="column-head">
        <h2>${escapeHtml(column.title)}</h2>
        <span class="count">${tasks.length}</span>
      </header>
      <div class="column-body"></div>`;
    const body = node.querySelector('.column-body');

    for (const task of tasks) {
      const card = el('card-template').content.firstElementChild.cloneNode(true);
      card.dataset.id = task.id;
      card.dataset.priority = task.priority;
      card.dataset.column = task.column;
      card.querySelector('.kind').textContent = KIND_LABEL[task.kind] ?? task.kind;
      card.querySelector('.kind').dataset.kind = task.kind;
      card.querySelector('.prio').textContent = PRIO_LABEL[task.priority] ?? '';
      card.querySelector('.card-title').textContent = task.title;
      card.querySelector('.card-desc').textContent = task.description;
      const summary = checksSummary(task);
      const checks = card.querySelector('.checks');
      checks.textContent = summary.text;
      checks.dataset.state = summary.state;
      if (task.column === 'verify') {
        const verdict = reviewSummary(task);
        const badge = document.createElement('span');
        badge.className = 'review-verdict';
        badge.dataset.state = verdict.state;
        badge.textContent = verdict.label;
        card.querySelector('.card-head').prepend(badge);
        card.dataset.review = verdict.state;
      }
      card.querySelector('.files').textContent = plural(
        task.files.length,
        'файл',
        'файла',
        'файлов',
      );
      card.addEventListener('click', () => openTask(task.id));
      card.addEventListener('dragstart', (event) => {
        event.dataTransfer.setData('text/plain', task.id);
        event.dataTransfer.effectAllowed = 'move';
      });
      body.append(card);
    }

    if (tasks.length === 0) {
      const empty = document.createElement('p');
      empty.className = 'empty';
      empty.textContent = column.hint;
      body.append(empty);
    }

    node.addEventListener('dragover', (event) => {
      event.preventDefault();
      node.classList.add('over');
    });
    node.addEventListener('dragleave', () => node.classList.remove('over'));
    node.addEventListener('drop', async (event) => {
      event.preventDefault();
      node.classList.remove('over');
      const id = event.dataTransfer.getData('text/plain');
      const task = state.tasks.find((entry) => entry.id === id);
      if (!task || task.column === node.dataset.column) return;
      await moveTask(task, node.dataset.column);
    });
    board.append(node);
  }
}

async function moveTask(task, column) {
  try {
    const updated = await api(`/api/tasks/${task.id}`, {
      method: 'PATCH',
      body: JSON.stringify({ column }),
    });
    Object.assign(task, updated);
    renderBoard();
  } catch (error) {
    alert(`Не удалось переместить: ${error.message}`);
  }
}

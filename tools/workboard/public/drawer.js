import { api } from './api.js';
import { el, escapeHtml } from './dom.js';
import { state, KIND_LABEL, PRIO_LABEL, CHECK_LABEL } from './state.js';
import { renderBoard } from './board.js';

let onOpenFile;
export function configureDrawer(openFile) {
  onOpenFile = openFile;
}

export function openTask(id) {
  state.openId = id;
  const task = state.tasks.find((entry) => entry.id === id);
  if (!task) return;
  const drawer = el('drawer');
  drawer.classList.remove('hidden');
  drawer.innerHTML = `
    <div class="drawer-head">
      <h2>Задача</h2>
      <button class="ghost" id="close-drawer" aria-label="Закрыть">✕</button>
    </div>
    <label class="field"><span>Название</span><input id="t-title" maxlength="200" /></label>
    <div class="row">
      <label class="field" style="flex:1"><span>Колонка</span>
        <select id="t-column">
          ${state.columns.map((c) => `<option value="${c.id}">${escapeHtml(c.title)}</option>`).join('')}
        </select>
      </label>
      <label class="field" style="flex:1"><span>Тип</span>
        <select id="t-kind">
          ${Object.entries(KIND_LABEL)
            .map(([value, label]) => `<option value="${value}">${label}</option>`)
            .join('')}
        </select>
      </label>
      <label class="field" style="flex:1"><span>Приоритет</span>
        <select id="t-priority">
          ${Object.entries(PRIO_LABEL)
            .map(([value, label]) => `<option value="${value}">${label}</option>`)
            .join('')}
        </select>
      </label>
    </div>
    <label class="field"><span>Описание</span><textarea id="t-desc" rows="6"></textarea></label>
    <label class="field"><span>Файлы (по одному в строке, относительно корня репозитория)</span>
      <textarea id="t-files" rows="3" placeholder="docs/adr/0049-character-visibility.md"></textarea>
    </label>
    <div class="field"><span>Проверки</span><div class="checks-list" id="t-checks"></div>
      <button class="ghost" id="add-check">+ проверка</button>
    </div>
    <div class="field"><span>Файлы задачи</span><div class="file-links" id="t-file-links"></div></div>
    <div class="drawer-actions">
      <button class="danger" id="delete-task">Удалить</button>
      <button class="primary" id="save-task">Сохранить</button>
    </div>`;

  drawer.querySelector('#t-title').value = task.title;
  drawer.querySelector('#t-column').value = task.column;
  drawer.querySelector('#t-kind').value = task.kind;
  drawer.querySelector('#t-priority').value = task.priority;
  drawer.querySelector('#t-desc').value = task.description;
  drawer.querySelector('#t-files').value = task.files.join('\n');

  const checksNode = drawer.querySelector('#t-checks');
  const renderChecks = (checks) => {
    checksNode.innerHTML = '';
    checks.forEach((check, index) => {
      const row = document.createElement('div');
      row.className = `check ${check.state}`;
      row.innerHTML = `
        <select aria-label="Состояние проверки">
          ${Object.entries(CHECK_LABEL)
            .map(
              ([value, label]) =>
                `<option value="${value}" ${value === check.state ? 'selected' : ''}>${label}</option>`,
            )
            .join('')}
        </select>
        <div style="display:grid;gap:4px">
          <input class="check-label" placeholder="Что проверено" />
          <input class="check-note" placeholder="Результат: команда, вывод, наблюдение" />
        </div>`;
      row.querySelector('.check-label').value = check.label;
      row.querySelector('.check-note').value = check.note;
      row.querySelector('select').addEventListener('change', (event) => {
        row.className = `check ${event.target.value}`;
      });
      row.dataset.index = String(index);
      checksNode.append(row);
    });
  };
  const collectChecks = () =>
    [...checksNode.querySelectorAll('.check')]
      .map((row) => ({
        state: row.querySelector('select').value,
        label: row.querySelector('.check-label').value,
        note: row.querySelector('.check-note').value,
      }))
      .filter((check) => check.label.trim() !== '' || check.note.trim() !== '');
  renderChecks(task.checks);

  drawer.querySelector('#add-check').addEventListener('click', () => {
    const checks = collectChecks();
    checks.push({ state: 'pending', label: '', note: '' });
    renderChecks(checks);
  });

  const renderLinks = (files) => {
    const holder = drawer.querySelector('#t-file-links');
    holder.innerHTML = '';
    if (files.length === 0) {
      holder.innerHTML = '<span class="muted">Файлы не указаны.</span>';
      return;
    }
    for (const file of files) {
      const button = document.createElement('button');
      button.className = 'ghost';
      button.textContent = file;
      button.addEventListener('click', () => {
        closeDrawer();
        onOpenFile(file);
      });
      holder.append(button);
    }
  };
  const refreshLinks = () => {
    const files = drawer
      .querySelector('#t-files')
      .value.split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
    renderLinks(files);
    return files;
  };
  drawer.querySelector('#t-files').addEventListener('input', refreshLinks);
  refreshLinks();

  drawer.querySelector('#close-drawer').addEventListener('click', closeDrawer);
  drawer.querySelector('#save-task').addEventListener('click', async () => {
    const files = refreshLinks();
    try {
      const updated = await api(`/api/tasks/${task.id}`, {
        method: 'PATCH',
        body: JSON.stringify({
          title: drawer.querySelector('#t-title').value,
          column: drawer.querySelector('#t-column').value,
          kind: drawer.querySelector('#t-kind').value,
          priority: drawer.querySelector('#t-priority').value,
          description: drawer.querySelector('#t-desc').value,
          files,
          checks: collectChecks(),
        }),
      });
      Object.assign(task, updated);
      renderBoard();
      closeDrawer();
    } catch (error) {
      alert(`Не удалось сохранить: ${error.message}`);
    }
  });
  drawer.querySelector('#delete-task').addEventListener('click', async () => {
    if (!confirm(`Удалить «${task.title}»?`)) return;
    await api(`/api/tasks/${task.id}`, { method: 'DELETE' });
    state.tasks = state.tasks.filter((entry) => entry.id !== task.id);
    renderBoard();
    closeDrawer();
  });
}

export function closeDrawer() {
  state.openId = null;
  el('drawer').classList.add('hidden');
}

export function newTask() {
  const title = prompt('Название задачи');
  if (!title) return;
  api('/api/tasks', {
    method: 'POST',
    body: JSON.stringify({ title, column: 'backlog', kind: 'task' }),
  })
    .then((task) => {
      state.tasks.unshift(task);
      renderBoard();
      openTask(task.id);
    })
    .catch((error) => alert(`Не удалось создать: ${error.message}`));
}

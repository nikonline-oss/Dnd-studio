// Composition only: each view owns its rendering; API/auth and persistence have one source.
import { api, TOKEN } from './api.js';
import { el, escapeHtml } from './dom.js';
import { state } from './state.js';
import { configureBoard, renderBoard } from './board.js';
import { configureDrawer, openTask, closeDrawer, newTask } from './drawer.js';
import { loadTree, openFile } from './files.js';
import { loadChanges } from './changes.js';
import { createNotifications } from './notifications.js';

const views = ['board', 'notifications', 'files', 'changes'];
const notifications = createNotifications({ openTask });
let taskRevision = '';
let refreshing = false;
configureBoard(openTask);
configureDrawer((path) => {
  switchView('files');
  void openFile(path);
});

function switchView(view) {
  if (!views.includes(view)) view = 'board';
  state.view = view;
  for (const name of views) el(name).classList.toggle('hidden', name !== view);
  document.querySelectorAll('.tab').forEach((tab) => {
    const active = tab.dataset.view === view;
    tab.classList.toggle('active', active);
    tab.setAttribute('aria-selected', String(active));
    tab.tabIndex = active ? 0 : -1;
  });
  el('new-task').classList.toggle('hidden', view !== 'board');
  el('review-overview').classList.toggle('hidden', view !== 'board');
  el('filter').classList.toggle('hidden', !['board', 'notifications'].includes(view));
  el('filter').placeholder =
    view === 'notifications' ? 'Поиск по вопросам и ответам…' : 'Фильтр по названию, файлу…';
  if (location.hash !== `#${view}`) history.replaceState(null, '', `#${view}`);
  if (view === 'files' && !el('tree').childElementCount) void loadTree().catch(showFailure);
  if (view === 'changes') void loadChanges().catch(showFailure);
  if (view === 'notifications') void notifications.refresh().catch(() => {});
}

function showFailure(error) {
  el('branch').textContent = `Ошибка обновления: ${error.message}`;
}

async function refreshTasks() {
  const data = await api('/api/tasks');
  const revision = JSON.stringify(data);
  if (revision === taskRevision) return;
  taskRevision = revision;
  state.columns = data.columns;
  state.tasks = data.tasks;
  renderBoard();
}

async function refresh() {
  if (refreshing || document.hidden) return;
  refreshing = true;
  try {
    const results = await Promise.allSettled([refreshTasks(), notifications.refresh()]);
    if (results[0].status === 'rejected') showFailure(results[0].reason);
  } finally {
    refreshing = false;
  }
}

async function start() {
  document.querySelectorAll('.tab').forEach((tab) => {
    tab.addEventListener('click', () => switchView(tab.dataset.view));
    tab.addEventListener('keydown', (event) => {
      if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
      event.preventDefault();
      const current = views.indexOf(tab.dataset.view);
      const index =
        event.key === 'Home'
          ? 0
          : event.key === 'End'
            ? views.length - 1
            : (current + (event.key === 'ArrowRight' ? 1 : -1) + views.length) % views.length;
      switchView(views[index]);
      document.querySelector(`[data-view="${views[index]}"]`).focus();
    });
  });
  el('new-task').addEventListener('click', newTask);
  el('filter').addEventListener('input', (event) => {
    state.filter = event.target.value;
    renderBoard();
    notifications.filter(event.target.value);
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') closeDrawer();
  });
  window.addEventListener('hashchange', () => switchView(location.hash.slice(1)));
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) void refresh();
  });
  switchView(location.hash.slice(1));
  try {
    await refreshTasks();
  } catch (error) {
    el('board').innerHTML =
      `<p class="empty">Не удалось загрузить задачи: ${escapeHtml(error.message)}${TOKEN ? '' : ' — возможно, нужен адрес с ?token=…'}</p>`;
  }
  await notifications.refresh().catch(() => {});
  try {
    const changes = await api('/api/changes');
    el('branch').textContent = `${changes.branch} · ${changes.files.length} изменений`;
  } catch (error) {
    showFailure(error);
  }
  setInterval(() => void refresh(), 3000);
}
void start();

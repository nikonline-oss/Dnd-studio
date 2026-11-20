import { api } from './api.js';
import { el, escapeHtml } from './dom.js';

export async function loadChanges() {
  const changes = await api('/api/changes');
  const holder = el('change-list');
  holder.innerHTML = '';
  const summary = document.createElement('div');
  summary.className = 'muted';
  summary.style.cssText = 'padding:6px;font-size:12px;line-height:1.5';
  summary.textContent = `${changes.branch} · ${changes.head} · ${changes.files.length} изменённых файлов`;
  holder.append(summary);
  for (const file of changes.files) {
    const button = document.createElement('button');
    button.className = 'change';
    button.innerHTML = `<span class="code">${escapeHtml(file.code || '?')}</span><span>${escapeHtml(file.path)}</span>`;
    button.addEventListener('click', () => {
      holder.querySelectorAll('button.active').forEach((b) => b.classList.remove('active'));
      button.classList.add('active');
      void openDiff(file.path);
    });
    holder.append(button);
  }
  if (changes.files.length === 0) {
    const empty = document.createElement('p');
    empty.className = 'empty';
    empty.textContent = 'Рабочее дерево чистое.';
    holder.append(empty);
  }
}

async function openDiff(path) {
  try {
    const result = await api(`/api/diff?path=${encodeURIComponent(path)}`);
    const diff = el('diff');
    diff.textContent = result.diff.trim() || 'Изменений в файле нет (возможно, новый файл пуст).';
  } catch (error) {
    el('diff').textContent = `Не удалось получить diff: ${error.message}`;
  }
}

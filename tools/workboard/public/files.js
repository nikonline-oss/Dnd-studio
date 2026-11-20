import { api } from './api.js';
import { el, escapeHtml } from './dom.js';
import { markdown } from './markdown.js';

export async function loadTree() {
  const nodes = await api('/api/tree?path=docs');
  el('tree').innerHTML = '';
  el('tree').append(renderTree(nodes));
}

function renderTree(nodes) {
  const list = document.createElement('ul');
  for (const node of nodes) {
    const item = document.createElement('li');
    if (node.type === 'dir') {
      item.className = 'dir';
      const label = document.createElement('span');
      label.textContent = node.name;
      item.append(label, renderTree(node.children ?? []));
    } else {
      const button = document.createElement('button');
      button.textContent = node.name;
      button.dataset.path = node.path;
      button.addEventListener('click', () => {
        el('tree')
          .querySelectorAll('button.active')
          .forEach((b) => b.classList.remove('active'));
        button.classList.add('active');
        void openFile(node.path);
      });
      item.append(button);
    }
    list.append(item);
  }
  return list;
}

export async function openFile(path) {
  try {
    const file = await api(`/api/file?path=${encodeURIComponent(path)}`);
    const doc = el('doc');
    doc.innerHTML = '';
    const head = document.createElement('div');
    head.className = 'muted';
    head.style.marginBottom = '12px';
    head.textContent = file.path;
    doc.append(head);
    const body = document.createElement('div');
    if (path.endsWith('.md')) {
      body.innerHTML = markdown(file.text);
    } else {
      const pre = document.createElement('pre');
      pre.textContent = file.text;
      body.append(pre);
    }
    doc.append(body);
  } catch (error) {
    el('doc').innerHTML = `<p class="muted">Не удалось открыть: ${escapeHtml(error.message)}</p>`;
  }
}

import { escapeHtml } from './dom.js';
import { post } from './api.js';

const STATUS = { pending: 'Нужен ответ', answered: 'Ответ сохранён', resolved: 'Принято в работу' };
const DELIVERY = {
  pending: 'Ожидает передачи Codex',
  sending: 'Передаём ответ Codex…',
  queued: 'Передано в беседу Codex',
  failed: 'Не удалось подтвердить продолжение',
  unavailable: 'Автопродолжение не подключено',
  uncertain: 'Передача прервана перезапуском',
};

export function notificationCard(item, { refresh, openTask }) {
  const node = document.createElement('article');
  node.className = 'notification-card';
  node.dataset.id = item.id;
  node.dataset.status = item.status;
  const status =
    item.kind === 'notice'
      ? item.status === 'pending'
        ? 'Уведомление'
        : 'Прочитано'
      : STATUS[item.status];
  node.innerHTML = `
    <div class="notification-meta"><span class="notification-status">${status}</span><time>${escapeHtml(new Date(item.createdAt).toLocaleString('ru'))}</time></div>
    <h2>${escapeHtml(item.title)}</h2>
    <p class="notification-description">${escapeHtml(item.description)}</p>
    <div class="notification-content"></div>
    <footer class="notification-footer"><code>${escapeHtml(item.id)}</code></footer>`;
  const content = node.querySelector('.notification-content');
  const footer = node.querySelector('footer');
  if (item.taskId) {
    const task = document.createElement('button');
    task.className = 'ghost';
    task.textContent = `Задача ${item.taskId}`;
    task.addEventListener('click', () => openTask(item.taskId));
    footer.append(task);
  }
  const error = document.createElement('p');
  error.className = 'notification-error';
  error.setAttribute('role', 'alert');
  const perform = async (button, action) => {
    button.disabled = true;
    error.textContent = '';
    try {
      await action();
      await refresh();
    } catch (failure) {
      error.textContent = `Не удалось сохранить: ${failure.message}`;
      button.disabled = false;
    }
  };

  if (item.kind === 'notice' && item.status === 'pending') {
    const button = document.createElement('button');
    button.textContent = 'Прочитано';
    button.addEventListener('click', () =>
      perform(button, () =>
        post(`/api/notifications/${item.id}/resolve`, { note: 'Прочитано владельцем' }),
      ),
    );
    content.append(button);
  } else if (item.status === 'pending') {
    const form = document.createElement('form');
    form.className = 'notification-answer';
    const legend = item.options.length
      ? `<fieldset><legend>Выберите вариант или напишите свой ответ</legend>${item.options
          .map(
            (option) => `
      <label class="answer-option">
        <input type="radio" name="option" value="${escapeHtml(option.id)}" />
        <span><strong>${escapeHtml(option.label)}</strong>${option.recommended ? '<span class="recommended">Рекомендуется</span>' : ''}
        ${option.description ? `<span class="option-description">${escapeHtml(option.description)}</span>` : ''}</span>
      </label>`,
          )
          .join('')}</fieldset>`
      : '';
    form.innerHTML = `${legend}
      <label class="field"><span>${item.options.length ? 'Комментарий или свой вариант' : 'Ваш ответ'}</span>
      <textarea name="text" rows="3" maxlength="8000" placeholder="Можно ответить своими словами"></textarea></label>
      <div class="answer-actions"><button class="ghost" type="button" data-clear>Снять выбор</button><button class="primary" type="submit">Отправить ответ</button></div>`;
    form.querySelector('[data-clear]').addEventListener('click', () => {
      form.querySelectorAll('[name=option]').forEach((radio) => {
        radio.checked = false;
      });
    });
    if (!item.options.length) form.querySelector('[data-clear]').remove();
    form.addEventListener('submit', (event) => {
      event.preventDefault();
      const data = new FormData(form);
      const optionId = data.get('option') ?? '';
      const text = String(data.get('text') ?? '').trim();
      if (!optionId && !text) {
        error.textContent = 'Выберите вариант или напишите ответ.';
        return;
      }
      void perform(form.querySelector('[type=submit]'), () =>
        post(`/api/notifications/${item.id}/answer`, { optionId, text }),
      );
    });
    content.append(form);
  } else if (item.answer) {
    const answer = document.createElement('div');
    answer.className = 'saved-answer';
    const selected = item.options.find((option) => option.id === item.answer.optionId);
    answer.innerHTML = '<strong>Ваш ответ</strong>';
    const value = document.createElement('p');
    value.textContent = [selected?.label, item.answer.text].filter(Boolean).join('\n');
    answer.append(value);
    content.append(answer);
  }
  if (item.status === 'answered') {
    const delivery = document.createElement('p');
    delivery.className = 'notification-delivery';
    delivery.textContent = DELIVERY[item.delivery.state] ?? item.delivery.state;
    content.append(delivery);
    if (item.delivery.error) {
      const detail = document.createElement('p');
      detail.className = 'notification-error';
      detail.textContent = item.delivery.error;
      content.append(detail);
    }
    if (['failed', 'unavailable', 'uncertain'].includes(item.delivery.state)) {
      const retry = document.createElement('button');
      retry.textContent = 'Повторить передачу';
      retry.addEventListener('click', () =>
        perform(retry, () => post(`/api/notifications/${item.id}/retry`)),
      );
      content.append(retry);
    }
  }
  if (item.resolution?.note) {
    const resolution = document.createElement('p');
    resolution.className = 'notification-resolution';
    resolution.textContent = item.resolution.note;
    content.append(resolution);
  }
  content.append(error);
  return node;
}

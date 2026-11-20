import { api } from './api.js';
import { el } from './dom.js';
import { notificationCard } from './notification-card.js';

/** Preserve each unchanged card's DOM: polling must not erase a draft or keyboard focus. */
export function createNotifications({ openTask }) {
  const container = el('notification-list');
  const cards = new Map();
  let items = [];
  let filter = '';

  function render() {
    const seen = new Set();
    const ordered = [...items].sort((a, b) => (a.status !== 'pending') - (b.status !== 'pending'));
    for (const item of ordered) {
      seen.add(item.id);
      const signature = JSON.stringify(item);
      let card = cards.get(item.id);
      if (!card || card.signature !== signature) {
        const node = notificationCard(item, { refresh, openTask });
        if (card) card.node.replaceWith(node);
        card = { signature, node };
        cards.set(item.id, card);
      }
      card.node.hidden =
        filter &&
        !`${item.title} ${item.description} ${item.answer?.text ?? ''}`
          .toLowerCase()
          .includes(filter);
      // insertBefore only when order changed; re-appending a focused form can blur it.
      const position = [...seen].length - 1;
      if (container.children[position] !== card.node)
        container.insertBefore(card.node, container.children[position] ?? null);
    }
    for (const [id, card] of cards) {
      if (!seen.has(id)) {
        card.node.remove();
        cards.delete(id);
      }
    }
    el('notifications-empty').hidden = items.some((item) => !cards.get(item.id).node.hidden);
    const count = items.filter((item) => item.status === 'pending').length;
    el('notification-count').textContent = String(count);
    el('notification-count').hidden = !count;
    document.title = `${count ? `(${count}) ` : ''}DndStudio — доска работ`;
  }

  async function refresh() {
    try {
      const [data, agent] = await Promise.all([api('/api/notifications'), api('/api/agent')]);
      items = data.notifications;
      render();
      el('notifications-error').textContent = '';
      el('agent-status').textContent = agent.connected
        ? 'Ответы передаются в подключённую беседу Codex. Статус передачи виден под каждым ответом.'
        : 'Автопродолжение не подключено. Ответы сохраняются на доске; передача станет доступна после подключения Codex.';
    } catch (error) {
      el('notifications-error').textContent =
        `Не удалось обновить уведомления: ${error.message}. Показаны последние полученные данные.`;
      throw error;
    }
  }
  return {
    refresh,
    filter(value) {
      filter = value.toLowerCase();
      render();
    },
  };
}

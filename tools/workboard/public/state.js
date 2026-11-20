export const KIND_LABEL = { task: 'задача', bug: 'баг', question: 'вопрос' };
export const PRIO_LABEL = { high: 'высокий', normal: 'обычный', low: 'низкий' };
export const CHECK_LABEL = { pass: 'пройдено', fail: 'провалено', pending: 'не проверено' };
export const COLUMN_ORDER = ['backlog', 'doing', 'verify', 'done'];

export const state = {
  columns: [],
  tasks: [],
  filter: '',
  view: 'board',
  openId: null,
  file: null,
};

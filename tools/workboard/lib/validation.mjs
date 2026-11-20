import { HttpError } from './http.mjs';

export function text(value, name, max, { required = false } = {}) {
  if (value === undefined || value === null) value = '';
  if (typeof value !== 'string') throw new HttpError(400, `${name} must be text`);
  const result = value.trim();
  if (required && !result) throw new HttpError(400, `${name} is required`);
  if (result.length > max) throw new HttpError(400, `${name} is too long (max ${max})`);
  return result;
}

export function list(value, name, max) {
  if (!Array.isArray(value) || value.length > max) {
    throw new HttpError(400, `${name} must be an array of at most ${max} entries`);
  }
  return value;
}

export function find(items, needle, name = 'item') {
  const exact = items.find((item) => item.id === needle);
  if (exact) return exact;
  const matches = items.filter((item) => item.id.startsWith(needle));
  if (matches.length === 1) return matches[0];
  if (matches.length === 0) throw new HttpError(404, `no ${name} matches ${needle}`);
  throw new HttpError(409, `${needle} matches ${matches.length} entries; use a longer id`);
}

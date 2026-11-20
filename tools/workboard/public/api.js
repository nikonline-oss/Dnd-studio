const queryToken = new URLSearchParams(location.search).get('token');
let savedToken = '';
try {
  if (queryToken !== null) sessionStorage.setItem('workboard-token', queryToken);
  savedToken = sessionStorage.getItem('workboard-token') ?? '';
} catch {
  /* The URL token still works when browser storage is unavailable. */
}

export const TOKEN = queryToken ?? savedToken;

export async function api(path, options = {}) {
  const response = await fetch(path, {
    ...options,
    headers: {
      'content-type': 'application/json',
      ...(TOKEN ? { authorization: `Bearer ${TOKEN}` } : {}),
      ...(options.headers ?? {}),
    },
    signal: options.signal ?? AbortSignal.timeout(10_000),
  });
  const body = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(body.error ?? `HTTP ${response.status}`);
  return body;
}

export function post(path, body = {}) {
  return api(path, { method: 'POST', body: JSON.stringify(body) });
}

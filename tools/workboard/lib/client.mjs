import { HttpError } from './http.mjs';

/** Only connection failures (or a locally unconfigured token) use the shared offline services.
 * Never turn server validation/authentication errors into a successful local overwrite. */
export async function request(path, { method = 'GET', body, local } = {}) {
  const token = process.env.WORKBOARD_TOKEN ?? '';
  if (process.env.WORKBOARD_OFFLINE === '1') return local();
  let response;
  try {
    response = await fetch(`${process.env.WORKBOARD_URL ?? 'http://127.0.0.1:8090'}${path}`, {
      method,
      headers: {
        'content-type': 'application/json',
        ...(token ? { authorization: `Bearer ${token}` } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: AbortSignal.timeout(3000),
    });
  } catch (error) {
    if (error.cause?.code === 'ECONNREFUSED') return local();
    throw error; // A timeout may follow a committed write; an offline retry could duplicate it.
  }
  if (response.status === 401 && !token) return local();
  const data = await response.json();
  if (!response.ok) throw new HttpError(response.status, data.error ?? `HTTP ${response.status}`);
  return data;
}

/** Checks what the core checks (ADR-0016) to give feedback before sending. */
export function sheetProblem(sheet: string): 'syntax' | 'not_object' | 'fraction' | null {
  let value: unknown;
  try {
    value = JSON.parse(sheet);
  } catch {
    return 'syntax';
  }
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return 'not_object';
  const integersOnly = (v: unknown): boolean => {
    if (typeof v === 'number') return Number.isSafeInteger(v);
    if (Array.isArray(v)) return v.every(integersOnly);
    if (typeof v === 'object' && v !== null) return Object.values(v).every(integersOnly);
    return true;
  };
  return integersOnly(value) ? null : 'fraction';
}

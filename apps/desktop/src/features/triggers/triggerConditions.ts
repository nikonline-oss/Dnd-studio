/** A blank optional expression is null; nonblank expressions retain their original spaces. */
export function optionalTriggerExpression(value: string): string | null {
  return value.trim() ? value : null;
}

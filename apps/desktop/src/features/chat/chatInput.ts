export type ChatInput =
  | { kind: 'text'; body: string }
  | { kind: 'roll'; expression: string; hidden: boolean }
  | { kind: 'empty' };

/** `/r` or `/roll` rolls publicly, `/gr` or `/gmroll` rolls hidden; anything else is text. */
export function parseChatInput(input: string): ChatInput {
  const text = input.trim();
  if (text === '') return { kind: 'empty' };
  const match = /^\/(r|roll|gr|gmroll)(?:\s+(.*))?$/is.exec(text);
  if (!match) return { kind: 'text', body: text };
  const command = (match[1] ?? '').toLowerCase();
  const expression = (match[2] ?? '').trim();
  if (expression === '') return { kind: 'empty' };
  return { kind: 'roll', expression, hidden: command === 'gr' || command === 'gmroll' };
}

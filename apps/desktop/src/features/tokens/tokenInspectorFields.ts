import type { TokenField } from '@/shared/ipc/client';
/** Recipient fallback for legacy servers and the campaign default. */
export const BASE_FIELDS: TokenField[] = ['name', 'size', 'character', 'conditions'];
/** All rows, in the existing inspector/policy UI order. */
export const INSPECTOR_FIELDS: TokenField[] = [
  'name',
  'size',
  'disposition',
  'character',
  'conditions',
  'effects',
  'position',
];

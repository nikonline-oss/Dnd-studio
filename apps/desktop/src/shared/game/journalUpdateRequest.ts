import type { Intent, JournalEntryMeta } from '@/shared/ipc/client';
import type { IntentRequest } from './useGame';

export type JournalUpdatePatch = Partial<
  Omit<Extract<Intent, { kind: 'update_journal_entry' }>, 'kind' | 'id'>
>;
/** Callers retain draft, permission, validation and version policies. */
export function journalUpdateRequest(
  entry: Pick<JournalEntryMeta, 'id' | 'version'>,
  patch: JournalUpdatePatch,
): IntentRequest {
  return {
    intent: {
      kind: 'update_journal_entry',
      id: entry.id,
      title: patch.title ?? null,
      markdown: patch.markdown ?? null,
      visibility: patch.visibility ?? null,
      players_can_edit: patch.players_can_edit ?? null,
      ...(patch.table === undefined ? {} : { table: patch.table }),
    },
    expectedVersion: entry.version,
  };
}

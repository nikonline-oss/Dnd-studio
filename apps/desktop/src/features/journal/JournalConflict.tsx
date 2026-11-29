import type { Dispatch, SetStateAction } from 'react';
import type { TFunction } from 'i18next';
import type { JournalEntryDto } from '@/shared/ipc/client';
import type { Content, SaveContent } from './journalEditorTypes';
interface Props {
  entry: Pick<JournalEntryDto, 'version'>;
  draft: Content | null;
  saveText: SaveContent;
  setConflict: Dispatch<SetStateAction<boolean>>;
  setDraft: Dispatch<SetStateAction<Content | null>>;
  t: TFunction;
}
export function JournalConflict({ entry, draft, saveText, setConflict, setDraft, t }: Props) {
  return (
    <div role="alert" className="notice">
      <p>{t('journal.conflict')}</p>
      <button
        type="button"
        onClick={() => {
          setConflict(false);
          if (draft !== null) saveText(draft, entry.version);
        }}
      >
        {t('journal.applyMine')}
      </button>
      <button
        type="button"
        onClick={() => {
          setConflict(false);
          setDraft(null);
        }}
      >
        {t('journal.discardMine')}
      </button>
    </div>
  );
}

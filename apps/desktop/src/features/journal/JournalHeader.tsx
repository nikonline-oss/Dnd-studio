import type { Dispatch, SetStateAction } from 'react';
import type { TFunction } from 'i18next';
import type { JournalEntryDto } from '@/shared/ipc/client';
import { InlineEdit } from '@/shared/ui/InlineEdit';
import type { Content, Picking, JournalMetadataPatch } from './journalEditorTypes';
interface Props {
  entry: Pick<JournalEntryDto, 'title'>;
  canEditText: boolean;
  preview: boolean;
  content: Content;
  update: (patch: JournalMetadataPatch) => void;
  setPickingCompendium: Dispatch<SetStateAction<boolean>>;
  setPicking: Dispatch<SetStateAction<Picking>>;
  setPreview: Dispatch<SetStateAction<boolean>>;
  t: TFunction;
}
export function JournalHeader({
  entry,
  canEditText,
  preview,
  content,
  update,
  setPickingCompendium,
  setPicking,
  setPreview,
  t,
}: Props) {
  return (
    <header className="journal-header">
      <h2>
        {canEditText ? (
          <InlineEdit
            value={entry.title}
            label={t('journal.rename')}
            onCommit={(title) => {
              update({ title });
            }}
          />
        ) : (
          entry.title
        )}
      </h2>
      <div className="inline">
        {canEditText && !preview && (
          <button
            type="button"
            onClick={() => {
              setPickingCompendium(true);
            }}
          >
            {t('journal.insertCompendiumLink')}
          </button>
        )}
        {canEditText && !preview && typeof content === 'string' && (
          <>
            <button
              type="button"
              onClick={() => {
                setPicking('link');
              }}
            >
              {t('journal.insertLink')}
            </button>
            <button
              type="button"
              onClick={() => {
                setPicking('picture');
              }}
            >
              {t('journal.insertPicture')}
            </button>
          </>
        )}
        {typeof content === 'string' && (
          <button
            type="button"
            aria-pressed={preview}
            onClick={() => {
              setPreview((p) => !p);
            }}
          >
            {preview ? t('journal.edit') : t('journal.preview')}
          </button>
        )}
      </div>
    </header>
  );
}

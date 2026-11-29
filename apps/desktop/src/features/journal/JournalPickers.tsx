import type { Dispatch, SetStateAction } from 'react';
import type { TFunction } from 'i18next';
import { ElementPicker } from '@/shared/ui/ElementPicker';
import { linkMarkdown } from '@/shared/ui/Markdown';
import { LinkPickerDialog } from './LinkPickerDialog';
import type { Content, Picking, JournalEditorRef } from './journalEditorTypes';
interface Props {
  picking: Picking;
  pickingCompendium: boolean;
  content: Content;
  editor: JournalEditorRef;
  setPicking: Dispatch<SetStateAction<Picking>>;
  setPickingCompendium: Dispatch<SetStateAction<boolean>>;
  setPendingLink: Dispatch<SetStateAction<string | null>>;
  t: TFunction;
}
export function JournalPickers({
  picking,
  pickingCompendium,
  content,
  editor,
  setPicking,
  setPickingCompendium,
  setPendingLink,
  t,
}: Props) {
  return (
    <>
      {picking === 'picture' && (
        <ElementPicker
          title={t('journal.insertPicture')}
          kinds={['asset']}
          onClose={() => {
            setPicking(null);
          }}
          onPick={({ id, name }) => {
            // Typed in at the cursor: saved with the text after the usual debounce.
            const alt = name.replace(/\.[a-z0-9]+$/i, '').replace(/[[\]]/g, '');
            editor.current?.insert(`![${alt}](asset:${id})`);
          }}
        />
      )}
      {pickingCompendium && (
        <LinkPickerDialog
          initialTab="compendium"
          onClose={() => {
            setPickingCompendium(false);
          }}
          onPick={(markdown) => {
            if (typeof content === 'string') editor.current?.insert(markdown);
            else setPendingLink(markdown);
          }}
        />
      )}
      {picking === 'link' && (
        <ElementPicker
          title={t('journal.insertLink')}
          kinds={['journal', 'map', 'character', 'board', 'asset', 'audio', 'playlist']}
          onClose={() => {
            setPicking(null);
          }}
          onPick={({ kind, id, name }) => {
            if (kind === 'asset' || kind === 'audio') {
              const label = name.replace(/[[\]\\]/g, '');
              editor.current?.insert(`${kind === 'asset' ? '!' : ''}[${label}](asset:${id})`);
            }
            if (kind === 'playlist') {
              editor.current?.insert(`[${name.replace(/[[\]\\]/g, '')}](playlist:${id})`);
            }
            if (kind === 'journal' || kind === 'map' || kind === 'character' || kind === 'board') {
              editor.current?.insert(linkMarkdown(kind, id, name));
            }
          }}
        />
      )}
    </>
  );
}

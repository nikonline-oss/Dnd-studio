import type { Dispatch, SetStateAction } from 'react';
import type { TFunction } from 'i18next';
import { CodeEditor } from '@/shared/ui/CodeEditor';
import { Markdown } from '@/shared/ui/Markdown';
import { TableGrid } from './TableGrid';
import type { Content, JournalEditorRef } from './journalEditorTypes';
interface Props {
  content: Content;
  text: string;
  canEditText: boolean;
  preview: boolean;
  pendingLink: string | null;
  setPendingLink: Dispatch<SetStateAction<string | null>>;
  setDraft: Dispatch<SetStateAction<Content | null>>;
  editor: JournalEditorRef;
  t: TFunction;
}
export function JournalContent({
  content,
  text,
  canEditText,
  preview,
  pendingLink,
  setPendingLink,
  setDraft,
  editor,
  t,
}: Props) {
  return typeof content !== 'string' ? (
    <TableGrid
      table={content}
      editable={canEditText}
      onChange={setDraft}
      insertIntoActive={pendingLink}
      onInserted={() => {
        setPendingLink(null);
      }}
    />
  ) : preview || !canEditText ? (
    <Markdown source={text} />
  ) : (
    <CodeEditor
      ref={editor}
      value={text}
      onChange={setDraft}
      label={t('journal.text')}
      language="markdown"
    />
  );
}

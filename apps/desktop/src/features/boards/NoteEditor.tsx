import { useState } from 'react';
import { useTranslation } from 'react-i18next';

export function NoteEditor({
  initial,
  onSave,
}: {
  initial: string;
  onSave: (markdown: string) => void;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState(initial);
  return (
    <textarea
      className="board-note-editor"
      aria-label={t('boards.noteText')}
      autoFocus
      value={text}
      onPointerDown={(e) => {
        e.stopPropagation();
      }}
      onChange={(e) => {
        setText(e.target.value);
      }}
      onBlur={() => {
        onSave(text);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') onSave(initial);
        if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) onSave(text);
      }}
    />
  );
}

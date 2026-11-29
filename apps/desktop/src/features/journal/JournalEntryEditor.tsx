import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useCampaign, useSubmitIntent } from '@/shared/game/useGame';
import { journalUpdateRequest } from '@/shared/game/journalUpdateRequest';
import { IntentRejected, type JournalEntryDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import type { CodeEditorHandle } from '@/shared/ui/CodeEditor';
import { ErrorText } from '@/shared/ui/ErrorText';
import { DRAFT_DEBOUNCE_MS, type Content } from './journalEditorTypes';
import { JournalHeader } from './JournalHeader';
import { JournalPickers } from './JournalPickers';
import { JournalActions } from './JournalActions';
import { JournalConflict } from './JournalConflict';
import { JournalContent } from './JournalContent';

export function Editor({ entry }: { entry: JournalEntryDto }) {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();
  const closeTab = useSelection((s) => s.closeTab);
  /** Local text (or table) not yet confirmed by the core; `null` = showing the stored one. */
  const [draft, setDraft] = useState<Content | null>(null);
  const [pendingLink, setPendingLink] = useState<string | null>(null);
  const [pickingCompendium, setPickingCompendium] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [preview, setPreview] = useState(false);
  /** Which picker is open: a picture or a link to insert at the cursor. */
  const [picking, setPicking] = useState<'picture' | 'link' | null>(null);
  const editor = useRef<CodeEditorHandle>(null);

  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const canEditText =
    isGm ||
    (campaign?.role === 'player' && entry.visibility === 'players' && entry.players_can_edit);
  const content: Content = draft ?? entry.table ?? entry.markdown;
  const text = typeof content === 'string' ? content : '';

  const saveText = (saved: Content, version: number) => {
    submit.mutate(
      journalUpdateRequest(
        { id: entry.id, version },
        {
          markdown: typeof saved === 'string' ? saved : null,
          table: typeof saved === 'string' ? null : saved,
        },
      ),
      {
        onSuccess: () => {
          // Keep typing that happened while the save was in flight.
          setDraft((current) => (current === saved ? null : current));
        },
        onError: (error) => {
          if (error instanceof IntentRejected && error.reason.code === 'stale_version') {
            setConflict(true);
          }
        },
      },
    );
  };

  // Debounced save of the draft (never while a conflict waits for the user's decision).
  useEffect(() => {
    if (draft === null || conflict) return;
    const timer = setTimeout(() => {
      saveText(draft, entry.version);
    }, DRAFT_DEBOUNCE_MS);
    return () => {
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- saveText is recreated every render
  }, [draft, conflict, entry.version]);

  // Leaving the entry within the debounce window must not lose the draft.
  const pending = useRef({ draft, conflict, version: entry.version, save: saveText });
  useEffect(() => {
    pending.current = { draft, conflict, version: entry.version, save: saveText };
  });
  useEffect(
    () => () => {
      const p = pending.current;
      if (p.draft !== null && !p.conflict) p.save(p.draft, p.version);
    },
    [],
  );

  const update = (patch: {
    title?: string;
    visibility?: 'gm' | 'players';
    players_can_edit?: boolean;
  }) => {
    submit.mutate(
      journalUpdateRequest(entry, {
        title: patch.title ?? null,
        visibility: patch.visibility ?? null,
        players_can_edit: patch.players_can_edit ?? null,
      }),
    );
  };

  return (
    <article className="journal-editor" aria-label={entry.title}>
      <JournalHeader
        entry={entry}
        canEditText={canEditText}
        preview={preview}
        content={content}
        update={update}
        setPickingCompendium={setPickingCompendium}
        setPicking={setPicking}
        setPreview={setPreview}
        t={t}
      />
      <JournalPickers
        picking={picking}
        pickingCompendium={pickingCompendium}
        content={content}
        editor={editor}
        setPicking={setPicking}
        setPickingCompendium={setPickingCompendium}
        setPendingLink={setPendingLink}
        t={t}
      />

      {isGm && (
        <JournalActions entry={entry} update={update} submit={submit} closeTab={closeTab} t={t} />
      )}

      {conflict && (
        <JournalConflict
          entry={entry}
          draft={draft}
          saveText={saveText}
          setConflict={setConflict}
          setDraft={setDraft}
          t={t}
        />
      )}

      <JournalContent
        content={content}
        text={text}
        canEditText={canEditText}
        preview={preview}
        pendingLink={pendingLink}
        setPendingLink={setPendingLink}
        setDraft={setDraft}
        editor={editor}
        t={t}
      />
      {draft !== null && !conflict && <p className="muted">{t('journal.unsaved')}</p>}
      <ErrorText error={conflict ? null : submit.error} />
    </article>
  );
}

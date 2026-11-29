import type { RefObject } from 'react';
import type { JournalTable } from '@/shared/ipc/client';
import type { CodeEditorHandle } from '@/shared/ui/CodeEditor';
import type { JournalUpdatePatch } from '@/shared/game/journalUpdateRequest';

/** UI-draft debounce: time since the last keystroke. */
export const DRAFT_DEBOUNCE_MS = 2000;
export type Content = string | JournalTable;
export type Picking = 'picture' | 'link' | null;
export type JournalEditorRef = RefObject<CodeEditorHandle | null>;
export type JournalMetadataPatch = {
  [K in 'title' | 'visibility' | 'players_can_edit']?: NonNullable<JournalUpdatePatch[K]>;
};
export type SaveContent = (saved: Content, version: number) => void;

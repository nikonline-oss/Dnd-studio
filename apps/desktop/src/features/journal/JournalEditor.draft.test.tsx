import { act, fireEvent, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { entry, setupJournal } from './journalTestSetup';
import { DRAFT_DEBOUNCE_MS } from './JournalEditor';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./journalTestCodeEditor')).TestCodeEditor,
}));
beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
  useSelection.getState().reset();
});
const tick = async (ms = DRAFT_DEBOUNCE_MS + 10) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};
async function type(value: string) {
  fireEvent.change(await screen.findByRole('textbox', { name: 'Entry text (Markdown)' }), {
    target: { value },
  });
}
describe('journal draft contracts', () => {
  it.each(['text', 'empty', 'table'] as const)(
    'keeps full content payload for %s',
    async (kind) => {
      const table = { columns: [{ name: 'A', width: 140 }], rows: [['old']] };
      const f = setupJournal('gm', kind === 'table' ? { ...entry, markdown: '', table } : entry);
      if (kind === 'table') {
        fireEvent.doubleClick(await screen.findByRole('gridcell', { name: 'old' }));
        fireEvent.change(screen.getByLabelText('A1'), { target: { value: 'new' } });
        fireEvent.keyDown(screen.getByLabelText('A1'), { key: 'Enter' });
      } else await type(kind === 'empty' ? '' : 'New text');
      await tick();
      expect(f.sent).toHaveLength(1);
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_journal_entry',
        id: entry.id,
        title: null,
        markdown: kind === 'table' ? null : kind === 'empty' ? '' : 'New text',
        visibility: null,
        players_can_edit: null,
        table: kind === 'table' ? { ...table, rows: [['new']] } : null,
      });
      expect(f.sent[0]?.expected_version).toBe(3);
    },
  );
  it('keeps typing done during an in-flight save and clears only the acknowledged draft', async () => {
    const f = setupJournal('gm');
    let accept: (v: unknown) => void = () => {};
    f.respondWith(
      () =>
        new Promise((resolve) => {
          accept = resolve;
        }),
    );
    await type('first');
    await tick();
    expect(f.sent).toHaveLength(1);
    await type('second');
    await act(async () => {
      f.replaceEntry({ ...entry, markdown: 'first', version: 4 });
      accept({ status: 'accepted', seq: 9 });
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue('second');
    expect(screen.getByText('Saving…')).toBeInTheDocument();
    await tick();
    expect(f.sent).toHaveLength(2);
    expect(f.sent[1]).toMatchObject({ expected_version: 4, intent: { markdown: 'second' } });
    await act(async () => {
      f.replaceEntry({ ...entry, markdown: 'second', version: 5 });
      accept({ status: 'accepted', seq: 10 });
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.queryByText('Saving…')).not.toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue('second');
  });
  it('reschedules a retained draft on version change without remounting its input', async () => {
    const f = setupJournal('gm');
    await type('mine');
    const input = screen.getByRole('textbox', { name: 'Entry text (Markdown)' });
    await tick(1200);
    await act(async () => {
      f.replaceEntry({ ...entry, markdown: 'theirs', version: 9 });
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toBe(input);
    expect(input).toHaveValue('mine');
    await tick(1200);
    expect(f.sent).toHaveLength(0);
    await tick(900);
    expect(f.sent).toHaveLength(1);
    expect(f.sent[0]?.expected_version).toBe(9);
  });
  it('applies a conflicted draft with the latest version and no table omission', async () => {
    const f = setupJournal('gm');
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'stale_version', current: 9 } }));
    await type('mine');
    await tick();
    expect(await screen.findByRole('alert')).toHaveTextContent('Someone changed this entry');
    await act(async () => {
      f.replaceEntry({ ...entry, markdown: 'theirs', version: 9 });
      await vi.advanceTimersByTimeAsync(10);
    });
    await tick(DRAFT_DEBOUNCE_MS * 2);
    expect(f.sent).toHaveLength(1);
    f.respondWith(() => ({ status: 'accepted', seq: 10 }));
    fireEvent.click(screen.getByRole('button', { name: 'Save mine over theirs' }));
    await tick(10);
    expect(f.sent).toHaveLength(2);
    expect(f.sent[1]).toMatchObject({
      expected_version: 9,
      intent: { markdown: 'mine', table: null },
    });
  });
  it('discards a conflict and displays the newest stored content without another write', async () => {
    const f = setupJournal('gm');
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'stale_version', current: 9 } }));
    await type('mine');
    await tick();
    await screen.findByRole('alert');
    await act(async () => {
      f.replaceEntry({ ...entry, markdown: 'theirs', version: 9 });
      await vi.advanceTimersByTimeAsync(10);
    });
    fireEvent.click(screen.getByRole('button', { name: 'Discard mine' }));
    await tick();
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue('theirs');
    expect(f.sent).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Discard mine' })).not.toBeInTheDocument();
  });
  it('does not flush an unresolved conflict on unmount', async () => {
    const f = setupJournal('gm');
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'stale_version', current: 9 } }));
    await type('mine');
    await tick();
    await screen.findByRole('alert');
    f.unmount();
    await tick();
    expect(f.sent).toHaveLength(1);
  });
  it('shows non-stale errors while retaining the draft without a conflict choice', async () => {
    const f = setupJournal('gm');
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    await type('mine');
    await tick();
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed to do this');
    expect(screen.queryByRole('button', { name: 'Discard mine' })).not.toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue('mine');
  });
  it('flushes the old entry when changing id and starts the new entry with a clean state', async () => {
    const other = { ...entry, id: 'other', title: 'Other', markdown: 'Second' };
    const f = setupJournal('gm', entry, { entries: [entry, other] });
    await type('old draft');
    await act(async () => {
      useSelection.getState().openJournal(other.id);
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(await screen.findByRole('article', { name: 'Other' })).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue('Second');
    expect(f.sent).toHaveLength(1);
    expect(f.sent[0]).toMatchObject({
      expected_version: 3,
      intent: { id: entry.id, markdown: 'old draft' },
    });
  });
});

import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { entry, setupJournal } from './journalTestSetup';
import { useSelection } from '@/shared/state/selection';

vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./journalTestCodeEditor')).TestCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});
describe('journal editor state and metadata', () => {
  it.each([
    ['gm', 'gm', false, true],
    ['co_gm', 'gm', false, true],
    ['player', 'gm', true, false],
    ['player', 'players', true, true],
    ['player', 'players', false, false],
    ['spectator', 'players', true, false],
  ] as const)(
    'keeps edit permission for %s/%s/%s',
    async (role, visibility, players_can_edit, editable) => {
      setupJournal(role, { ...entry, visibility, players_can_edit });
      await screen.findByRole('article', { name: entry.title });
      await waitFor(() => {
        expect(Boolean(screen.queryByRole('textbox', { name: 'Entry text (Markdown)' }))).toBe(
          editable,
        );
        expect(Boolean(screen.queryByRole('combobox', { name: 'Visibility' }))).toBe(
          role === 'gm' || role === 'co_gm',
        );
      });
    },
  );
  it('prefers explicit entryId and returns to selection when it is omitted', async () => {
    const other = { ...entry, id: 'second', title: 'Other', markdown: 'Second text' };
    const f = setupJournal('gm', entry, { entryId: other.id, entries: [entry, other] });
    expect(await screen.findByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue(
      'Second text',
    );
    f.rerenderEntry();
    expect(await screen.findByRole('article', { name: entry.title })).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Entry text (Markdown)' })).toHaveValue(
      entry.markdown,
    );
  });
  it('shows missing entries and renders nothing after deselection', async () => {
    const f = setupJournal('gm', entry, { missing: true });
    expect(await screen.findByText('This entry no longer exists')).toBeInTheDocument();
    await act(async () => {
      useSelection.setState({ journalId: null });
      await Promise.resolve();
    });
    expect(f.container).toBeEmptyDOMElement();
  });
  it('preserves preview across version and role updates without remounting the entry', async () => {
    const f = setupJournal('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Preview' }));
    await act(async () => {
      f.replaceEntry({ ...entry, version: 9, markdown: '# New' });
      await Promise.resolve();
    });
    expect(await screen.findByRole('heading', { name: 'New' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Edit' })).toHaveAttribute('aria-pressed', 'true');
    await act(async () => {
      f.replaceRole('player');
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.queryByRole('combobox', { name: 'Visibility' })).not.toBeInTheDocument();
    });
    await userEvent.click(screen.getByRole('button', { name: 'Edit' }));
    expect(
      screen.queryByRole('textbox', { name: 'Entry text (Markdown)' }),
    ).not.toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'New' })).toBeInTheDocument();
  });
  it.each(['title', 'visibility', 'players_can_edit'] as const)(
    'sends complete metadata packet without table for %s',
    async (field) => {
      const f = setupJournal('co_gm', {
        ...entry,
        visibility: 'players',
        players_can_edit: true,
        version: 9,
      });
      await screen.findByRole('textbox', { name: 'Entry text (Markdown)' });
      if (field === 'title') {
        await userEvent.dblClick(screen.getByText(entry.title));
        const name = screen.getByRole('textbox', { name: 'Rename' });
        await userEvent.clear(name);
        await userEvent.type(name, '  Renamed  {Enter}');
      } else if (field === 'visibility')
        await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Visibility' }), 'gm');
      else await userEvent.click(screen.getByRole('checkbox', { name: 'Players can edit' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(9);
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_journal_entry',
        id: entry.id,
        title: field === 'title' ? 'Renamed' : null,
        markdown: null,
        visibility: field === 'visibility' ? 'gm' : null,
        players_can_edit: field === 'players_can_edit' ? false : null,
      });
      expect(f.sent[0]?.intent).not.toHaveProperty('table');
    },
  );
  it('deletes with the latest version and closes the tab before acceptance', async () => {
    const f = setupJournal('gm', { ...entry, version: 9 });
    f.respondWith(() => new Promise(() => {}));
    await userEvent.click(await screen.findByRole('button', { name: 'Delete' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 9,
      intent: { kind: 'delete_journal_entry', id: entry.id },
    });
    expect(useSelection.getState().tabs).toHaveLength(0);
    expect(f.container).toBeEmptyDOMElement();
  });
});

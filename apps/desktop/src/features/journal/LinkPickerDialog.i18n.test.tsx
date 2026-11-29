import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { entry, meta, setupJournal } from './journalTestSetup';
import type { Snapshot } from '@/shared/ipc/client';
import i18n from '@/shared/i18n';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./journalTestCodeEditor')).TestCodeEditor,
}));
afterEach(async () => {
  await act(async () => {
    await i18n.changeLanguage('en');
    useSelection.getState().reset();
  });
});
const id = '0190a000-0000-7000-8000-000000000099';
const name = '[Old] \\ Place';
const snapshot = {
  journal: [meta({ id, title: name })],
  maps: [
    {
      id,
      name,
      background_asset_id: null,
      width: 10,
      height: 10,
      grid: { kind: 'none', cell_size: 70, offset_x: 0, offset_y: 0 },
      visible_to_players: true,
      version: 1,
    },
  ],
  characters: [
    { id, name, kind: 'pc', owner: null, status: 'active', sheet_json: '{}', version: 1 },
  ],
  boards: [{ id, name, sort_order: 0, visible_to_players: true, version: 1 }],
} satisfies Partial<Snapshot>;
const labels = {
  en: {
    elements: 'Elements',
    compendium: 'Compendia',
    placeholder: 'Select a compendium',
    journal: 'Entry',
    map: 'Map',
    character: 'Character',
    board: 'Board',
  },
  ru: {
    elements: 'Элементы',
    compendium: 'Компендиумы',
    placeholder: 'Выберите компендиум',
    journal: 'Запись',
    map: 'Карта',
    character: 'Персонаж',
    board: 'Доска',
  },
};
async function open(lang: 'ru' | 'en') {
  await i18n.changeLanguage(lang);
  const f = setupJournal('gm', { ...entry, markdown: '' }, { snapshot });
  const input = await screen.findByRole('textbox', { name: i18n.t('journal.text') });
  await userEvent.click(
    screen.getByRole('button', { name: i18n.t('journal.insertCompendiumLink') }),
  );
  return { ...f, input, dialog: screen.getByRole('dialog') };
}
describe('link picker translations through the journal UI', () => {
  it.each(['ru', 'en'] as const)(
    'localizes all controls and inserts a compendium link in %s',
    async (lang) => {
      const f = await open(lang),
        l = labels[lang];
      expect(within(f.dialog).getByRole('tab', { name: l.compendium })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      const combo = within(f.dialog).getByRole('combobox', { name: l.compendium });
      expect(within(combo).getByRole('option', { name: l.placeholder })).toHaveValue('');
      await userEvent.click(within(f.dialog).getByRole('tab', { name: l.elements }));
      for (const kind of ['journal', 'map', 'character', 'board'] as const)
        expect(
          within(f.dialog).getByRole('button', { name: `${l[kind]}: ${name}` }),
        ).toBeInTheDocument();
      expect(within(f.dialog).queryByText(/^journal\.linkTargets\./)).not.toBeInTheDocument();
      await userEvent.click(within(f.dialog).getByRole('tab', { name: l.compendium }));
      await userEvent.selectOptions(
        await within(f.dialog).findByRole('combobox', { name: l.compendium }),
        'rules/lore',
      );
      await userEvent.click(await within(f.dialog).findByRole('button', { name: 'Zeus' }));
      expect(f.input).toHaveValue('[Zeus](compendium:rules/lore/god)');
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(f.sent).toHaveLength(0);
    },
  );
  it.each(
    (['ru', 'en'] as const).flatMap((lang) =>
      (['journal', 'map', 'character', 'board'] as const).map((kind) => ({ lang, kind })),
    ),
  )(
    'chooses $kind in $lang while preserving Markdown and close behavior',
    async ({ lang, kind }) => {
      const f = await open(lang),
        l = labels[lang];
      await userEvent.click(within(f.dialog).getByRole('tab', { name: l.elements }));
      await userEvent.click(within(f.dialog).getByRole('button', { name: `${l[kind]}: ${name}` }));
      expect(f.input).toHaveValue(`[Old  Place](${kind}:${id})`);
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(f.sent).toHaveLength(0);
    },
  );
});

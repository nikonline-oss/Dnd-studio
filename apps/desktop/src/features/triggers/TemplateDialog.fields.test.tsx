import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { plugin, setupTemplate, template } from './templateTestSetup';
import type { PluginDto } from '@/shared/ipc/client';
import i18n from '@/shared/i18n';
import { useSelection } from '@/shared/state/selection';
afterEach(async () => {
  useSelection.getState().reset();
  await i18n.changeLanguage('en');
});
const rules: PluginDto = {
  ...plugin([]),
  id: 'rules',
  kind: 'system',
  system: {
    sheet_schema: { type: 'object' },
    sheet_layout: { type: 'section', children: [] },
    computed: {},
    initiative: '1d6',
    resources: [{ id: 'hp', label: 'Health', value: '@hp', max: '@max' }],
    health_thresholds: [75, 25, 0],
    rolls: [{ id: 'hit', label: 'Hit', dice: '1d6' }],
    conditions: [{ id: 'prone', label: 'Prone' }],
    inventory: null,
  },
};

describe('template fields and selection', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps role visibility for %s',
    async (role) => {
      const f = await setupTemplate({ role });
      expect(screen.queryByRole('dialog') !== null).toBe(role === 'gm' || role === 'co_gm');
      expect(f.sent).toHaveLength(0);
    },
  );
  it('hides a missing board and shows the no-template hint without inventing fields', async () => {
    const f = await setupTemplate({ snapshot: { boards: [] } });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    f.replaceSnapshot({
      boards: [
        { id: 'board', name: 'Board', sort_order: 0, visible_to_players: false, version: 1 },
      ],
      plugins: [],
    });
    expect(
      await screen.findByText('The installed plugins have no trigger templates.'),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Create trigger' })).toBeDisabled();
  });
  it.each(['en', 'ru'])('uses %s labels and truthy description fallback', async (lang) => {
    await i18n.changeLanguage(lang);
    await setupTemplate({
      templates: [
        template(),
        template({
          id: 'other',
          name: 'Other',
          description: { en: 'Description', ru: 'Описание' },
        }),
      ],
    });
    const first = screen.getAllByRole('option')[0];
    expect(first).toHaveTextContent(lang === 'ru' ? 'Шаблон' : 'Template');
    expect(first).toHaveTextContent('plugin');
    expect(screen.getAllByRole('option')[1]).toHaveTextContent(
      lang === 'ru' ? 'Описание' : 'Description',
    );
    await userEvent.click(first as HTMLElement);
    expect(
      screen.getByRole('textbox', { name: lang === 'ru' ? 'Значение' : 'Value' }),
    ).toBeInTheDocument();
  });
  it('clears values even when clicking the same template, and preserves chosen on plugin replacement/removal', async () => {
    const f = await setupTemplate();
    await userEvent.click(screen.getByRole('option'));
    fireEvent.change(screen.getByRole('textbox', { name: 'Value' }), {
      target: { value: 'draft' },
    });
    await userEvent.click(screen.getByRole('option'));
    expect(screen.getByRole('textbox', { name: 'Value' })).toHaveValue('');
    fireEvent.change(screen.getByRole('textbox', { name: 'Value' }), { target: { value: 'kept' } });
    f.replaceSnapshot({ plugins: [plugin([template({ name: 'Changed' })])] });
    await waitFor(() => {
      expect(screen.getByRole('option')).toHaveTextContent('Changed');
    });
    expect(screen.getByRole('option')).toHaveAttribute('aria-selected', 'false');
    expect(screen.getByRole('textbox', { name: 'Value' })).toHaveValue('kept');
    f.replaceSnapshot({ plugins: [] });
    await screen.findByText('The installed plugins have no trigger templates.');
    expect(screen.getByRole('textbox', { name: 'Value' })).toHaveValue('kept');
    expect(screen.getByRole('button', { name: 'Create trigger' })).toBeEnabled();
  });
  it.each(['zone', 'board_node', 'board', 'map', 'journal', 'token'] as const)(
    'picks the real %s element into the parameter',
    async (kind) => {
      const f = await setupTemplate({
        templates: [template({ params: [{ id: 'value', label: 'Target', kind }] })],
      });
      await userEvent.click(screen.getByRole('option'));
      await userEvent.click(screen.getByRole('button', { name: 'Pick: Target' }));
      const dialog = screen.getAllByRole('dialog').at(-1);
      if (!dialog) throw Error('missing picker');
      await userEvent.dblClick(within(dialog).getByRole('option'));
      expect(screen.getByRole('button', { name: 'Create trigger' })).toBeEnabled();
      await userEvent.click(screen.getByRole('button', { name: 'Create trigger' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(2);
      });
      const expected = kind === 'board_node' ? 'node' : kind;
      expect(f.sent[0]?.intent).toMatchObject({
        kind: 'create_trigger',
        definition: { name: expected },
      });
    },
  );
  it.each([
    ['roll', 'Hit', 'hit'],
    ['resource', 'Health', 'hp'],
    ['condition', 'Prone', 'prone'],
  ] as const)('uses current system options for %s', async (kind, label, id) => {
    const f = await setupTemplate({
      templates: [template({ params: [{ id: 'value', label: 'Choice', kind }] })],
      snapshot: {
        plugins: [plugin([template({ params: [{ id: 'value', label: 'Choice', kind }] })]), rules],
        system_plugin: 'rules',
      },
    });
    await userEvent.click(screen.getByRole('option'));
    const select = screen.getByRole('combobox', { name: 'Choice' });
    await userEvent.selectOptions(select, id);
    expect(select).toHaveValue(id);
    expect(screen.getByRole('option', { name: label })).toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('preserves missing rules input vs empty rules select and number/string completeness', async () => {
    const f = await setupTemplate({
      templates: [
        template({
          params: [
            { id: 'value', label: 'Choice', kind: 'roll' },
            { id: 'n', label: 'Count', kind: 'number' },
          ],
        }),
      ],
    });
    await userEvent.click(screen.getByRole('option'));
    const text = screen.getByRole('textbox', { name: 'Choice' });
    fireEvent.change(text, { target: { value: '  ' } });
    fireEvent.change(screen.getByRole('spinbutton', { name: 'Count' }), { target: { value: '0' } });
    expect(screen.getByRole('button', { name: 'Create trigger' })).toBeDisabled();
    fireEvent.change(text, { target: { value: 'anything' } });
    expect(screen.getByRole('button', { name: 'Create trigger' })).toBeEnabled();
    if (!rules.system) throw Error('rules missing');
    f.replaceSnapshot({
      plugins: [
        plugin([
          template({
            params: [
              { id: 'value', label: 'Choice', kind: 'roll' },
              { id: 'n', label: 'Count', kind: 'number' },
            ],
          }),
        ]),
        { ...rules, system: { ...rules.system, rolls: [] } },
      ],
      system_plugin: 'rules',
    });
    expect(await screen.findByRole('combobox', { name: 'Choice' })).toBeInTheDocument();
    expect(screen.queryByRole('textbox', { name: 'Choice' })).not.toBeInTheDocument();
  });
});

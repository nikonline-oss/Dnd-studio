import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { CompendiumView } from './CompendiumView';
import { queryKeys } from '@/shared/game/useGame';
import type { CampaignInfo, IntentEnvelope } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

describe('compendium character templates', () => {
  const template = {
    kind: 'npc',
    name: { en: 'Scout' },
    sheet_data: { attributes: { agility: 2 } },
  };
  async function setup(
    role: CampaignInfo['role'],
    reject: boolean | 'token' = false,
    data: unknown = { character_template: template },
    creaturePreview = false,
  ) {
    const sent: IntentEnvelope[] = [];
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false, staleTime: Infinity } },
    });
    client.setQueryData(queryKeys.campaign, { name: 'C', path: '/c', user_id: 'u1', role });
    client.setQueryData(queryKeys.snapshot, {
      system_plugin: creaturePreview ? 'generic-d6' : null,
      plugins: creaturePreview
        ? [
            {
              id: 'generic-d6',
              archive_sha256: 'a',
              system: {
                sheet_schema: {
                  type: 'object',
                  properties: {
                    attributes: { type: 'object', properties: { agility: { type: 'integer' } } },
                  },
                },
                sheet_layout: { type: 'text', text: 'Ordinary character form' },
                creature_sheet_layout: {
                  type: 'section',
                  label: 'Creature form',
                  children: [
                    { type: 'field', path: 'attributes.agility', label: 'Creature agility' },
                  ],
                },
                rolls: [],
                resources: [],
              },
            },
          ]
        : [],
      maps: [{ id: 'map1', name: 'Forest', width: 100, height: 80 }],
    });
    mockIPC((cmd, args) => {
      if (cmd === 'sheet_view') return { computed: {}, resources: [] };
      if (cmd === 'compendium_entries')
        return {
          entries: [{ id: 'scout', name: 'Scout', data }],
          total: 1,
        };
      if (cmd === 'submit_intent') {
        const envelope = (args as { envelope: IntentEnvelope }).envelope;
        sent.push(envelope);
        if (reject === true || (reject === 'token' && envelope.intent.kind === 'create_token'))
          throw new Error('creation failed');
        return { status: 'accepted', seq: 2 };
      }
      throw new Error(`unexpected ${cmd}`);
    });
    render(
      <QueryClientProvider client={client}>
        <CompendiumView compendiumKey="generic-d6/scouts" />
      </QueryClientProvider>,
    );
    await userEvent.click(await screen.findByRole('option', { name: 'Scout' }));
    return sent;
  }
  /** Creating a character opens its own modal; the opener keeps the entry's button label. */
  async function openCreateDialog() {
    await userEvent.click(screen.getByRole('button', { name: 'Create character' }));
    await screen.findByRole('dialog');
  }
  it.each(['gm', 'co_gm'] as const)(
    'lets %s create a sheet then place its linked token',
    async (role) => {
      const sent = await setup(role);
      await openCreateDialog();
      await userEvent.click(screen.getByRole('button', { name: 'Create' }));
      expect(
        await screen.findByRole('button', { name: 'Open character sheet' }),
      ).toBeInTheDocument();
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_character',
        character_kind: 'npc',
        name: 'Scout',
        owner: null,
        sheet_json: JSON.stringify(template.sheet_data),
      });
      await userEvent.selectOptions(
        screen.getByRole('combobox', { name: 'Map for token' }),
        'map1',
      );
      await userEvent.click(screen.getByRole('button', { name: 'Place token at map centre' }));
      await waitFor(() => {
        expect(sent).toHaveLength(2);
      });
      const character = sent[0]?.intent;
      const token = sent[1]?.intent;
      expect(token).toEqual({
        kind: 'create_token',
        id: expect.any(String) as unknown,
        character_id: character && 'id' in character ? character.id : null,
        map_id: 'map1',
        asset_id: null,
        name: 'Scout',
        x: 800,
        y: 640,
        rotation: 0,
        scale: 1,
        layer: 'tokens',
        visible: true,
        disposition: 'neutral',
      });
      expect(sent[1]?.expected_version).toBeNull();
      if (token?.kind !== 'create_token') throw new Error('No token command');
      await waitFor(() => {
        expect(useSelection.getState()).toMatchObject({
          mapId: 'map1',
          tokenId: token.id,
          active: { kind: 'map', id: 'map1' },
        });
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });
    },
  );
  it.each(['player', 'spectator'] as const)('does not offer creation to %s', async (role) => {
    await setup(role);
    expect(screen.queryByRole('button', { name: 'Create character' })).not.toBeInTheDocument();
  });
  it('previews the creature form without mutating or creating the entry', async () => {
    const data = structuredClone({ character_template: template });
    const sent = await setup('gm', false, data, true);
    await openCreateDialog();
    expect(await screen.findByText('Creature form')).toBeInTheDocument();
    expect(screen.queryByText('Ordinary character form')).not.toBeInTheDocument();
    expect(screen.getByText('Creature agility')).toBeInTheDocument();
    expect(sent).toHaveLength(0);
    expect(data).toEqual({ character_template: template });
    expect(screen.queryByText(/Character template:/)).not.toBeInTheDocument();
  });
  it('keeps the ordinary form for PC templates', async () => {
    await setup('gm', false, { character_template: { ...template, kind: 'pc' } }, true);
    await openCreateDialog();
    expect(await screen.findByText('Ordinary character form')).toBeInTheDocument();
    expect(screen.queryByText('Creature form')).not.toBeInTheDocument();
  });
  it('uses the instance name for both character and token', async () => {
    const sent = await setup('gm');
    await openCreateDialog();
    const input = screen.getByRole('textbox', { name: 'Character name' });
    await userEvent.clear(input);
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
    await userEvent.type(input, 'Forest scout');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    expect(await screen.findByRole('status')).toHaveTextContent('Forest scout');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Map for token' }), 'map1');
    await userEvent.click(screen.getByRole('button', { name: 'Place token at map centre' }));
    await waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    expect(sent[0]?.intent).toMatchObject({ name: 'Forest scout' });
    expect(sent[1]?.intent).toMatchObject({ name: 'Forest scout' });
  });
  it('does not offer placement after rejected character creation', async () => {
    const sent = await setup('gm', true);
    await openCreateDialog();
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
    expect(sent).toHaveLength(1);
  });
  it('keeps the created character dialog and selection after rejected token placement', async () => {
    useSelection.getState().reset();
    const sent = await setup('gm', 'token');
    await openCreateDialog();
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    await screen.findByRole('button', { name: 'Open character sheet' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Map for token' }), 'map1');
    await userEvent.click(screen.getByRole('button', { name: 'Place token at map centre' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Open character sheet' })).toBeInTheDocument();
    expect(useSelection.getState()).toMatchObject({ mapId: null, tokenId: null, active: null });
    expect(sent).toHaveLength(2);
  });
  it('offers no character form for an entry without a character template', async () => {
    // A stray "create character" form on every entry read as an unexplained dialog: an entry that
    // is not a character becomes an item or a skill instead.
    const data = Object.freeze({ description: 'A guide', agility: 2 });
    const sent = await setup('gm', false, data);
    expect(screen.queryByRole('button', { name: 'Create character' })).not.toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(sent).toHaveLength(0);
    expect(data).toEqual({ description: 'A guide', agility: 2 });
  });
  it.each([null, { kind: 'monster', sheet_data: {} }, { kind: 'npc', sheet_data: [] }])(
    'blocks an invalid template rather than falling back: %j',
    async (bad) => {
      const sent = await setup('gm', false, { character_template: bad });
      expect(screen.getByRole('alert')).toHaveTextContent('Invalid character template.');
      expect(screen.getByRole('button', { name: 'Create character' })).toBeDisabled();
      expect(sent).toHaveLength(0);
    },
  );
});

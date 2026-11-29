import { screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { setupChat, systemMessage, rollMessage } from './chatTestSetup';
import type { ChatMessageDto, PluginDto, SystemMessage } from '@/shared/ipc/client';
import i18n from '@/shared/i18n';

const plugin: PluginDto = {
  id: 'system',
  version: '1',
  kind: 'system',
  name: 'Test',
  license: 'MIT',
  attribution: null,
  archive_sha256: 'a'.repeat(64),
  system: {
    sheet_schema: {},
    sheet_layout: {},
    computed: {},
    initiative: '1d6',
    health_thresholds: [75, 25, 0],
    rolls: [],
    resources: [
      {
        id: 'energy',
        label: { en: 'Energy', ru: 'Энергия' },
        value: 'energy',
        max: 'energy_max',
      },
    ],
    conditions: [{ id: 'slow', label: { en: 'Slow', ru: 'Замедление' } }],
  },
};
const system = (id: string, message: SystemMessage): ChatMessageDto => ({
  ...systemMessage,
  id,
  system: message,
  at_ms: null,
});
afterEach(async () => {
  await i18n.changeLanguage('en');
});
describe('chat message presentation', () => {
  it.each(['en', 'ru'] as const)(
    'shows every system message and localized labels in %s',
    async (lang) => {
      await i18n.changeLanguage(lang);
      const cases: [SystemMessage, string, string][] = [
        [
          { code: 'character_submitted', name: 'Aria' },
          'Aria was submitted for approval',
          'Aria отправлен на одобрение',
        ],
        [{ code: 'character_approved', name: 'Aria' }, 'Aria was approved', 'Aria одобрен'],
        [
          { code: 'character_returned', name: 'Aria' },
          'Aria was returned for changes',
          'Aria возвращён на доработку',
        ],
        [{ code: 'narration', text: 'A door opens.' }, 'A door opens.', 'A door opens.'],
        [
          { code: 'resource_changed', name: 'Aria', resource: 'energy', delta: -2 },
          'Aria loses 2 (Energy)',
          'Aria: −2 (Энергия)',
        ],
        [
          { code: 'resource_changed', name: 'Aria', resource: 'energy', delta: 3 },
          'Aria gains 3 (Energy)',
          'Aria: +3 (Энергия)',
        ],
        [
          { code: 'condition_changed', name: 'Aria', condition: 'slow', added: true },
          'Aria is now Slow',
          'Aria: Замедление',
        ],
        [
          { code: 'condition_changed', name: 'Aria', condition: 'slow', added: false },
          'Aria is no longer Slow',
          'Aria больше не Замедление',
        ],
        [
          { code: 'item_given', name: 'Aria', item: 'Key' },
          'Aria receives Key',
          'Aria получает: Key',
        ],
        [
          { code: 'roll_requested', name: 'Aria', label: 'Check' },
          'Aria must roll (Check)',
          'Aria должен бросить кубик (Check)',
        ],
        [
          { code: 'roll_request_cancelled', name: 'Aria', label: 'Check' },
          "Aria's roll was cancelled (Check)",
          'Бросок Aria отменён (Check)',
        ],
        ...(['completed', 'countered', 'cancelled', 'invalid'] as const).map(
          (outcome, i): [SystemMessage, string, string] => [
            { code: 'plugin_action_resolved', label: { en: 'Strike', ru: 'Удар' }, outcome },
            [
              'Strike: completed',
              'Strike: countered',
              'Strike: cancelled by GM',
              'Strike: cancelled because conditions changed',
            ][i] ?? '',
            [
              'Удар: выполнено',
              'Удар: сорвано реакцией',
              'Удар: отменено мастером',
              'Удар: отменено из-за изменения условий',
            ][i] ?? '',
          ],
        ),
      ];
      const f = setupChat(
        'gm',
        cases.map(([m], i) => system(`system-${i}`, m)),
        undefined,
        [],
        { plugins: [plugin], system_plugin: plugin.id },
      );
      for (const [, en, ru] of cases)
        expect(await screen.findByText(lang === 'en' ? en : ru)).toBeInTheDocument();
      expect(f.container.querySelectorAll('.chat-line[data-kind="system"]')).toHaveLength(
        cases.length,
      );
      expect(
        [...f.container.querySelectorAll('.chat-line time')].every((el) => el.textContent === ''),
      ).toBe(true);
    },
  );
  it.each(['no-system', 'unknown-id', 'missing-conditions'] as const)(
    'preserves resource and condition fallback for %s',
    async (mode) => {
      const modified = structuredClone(plugin);
      if (modified.system && mode === 'missing-conditions') delete modified.system.conditions;
      const f = setupChat(
        'gm',
        [
          system('resource', {
            code: 'resource_changed',
            name: 'A',
            resource: 'missing',
            delta: 0,
          }),
          system('condition', {
            code: 'condition_changed',
            name: 'A',
            condition: mode === 'missing-conditions' ? 'slow' : 'missing',
            added: true,
          }),
        ],
        undefined,
        [],
        mode === 'no-system' ? {} : { plugins: [modified], system_plugin: modified.id },
      );
      expect(await screen.findByText('A gains 0 (missing)')).toBeInTheDocument();
      expect(
        screen.getByText(mode === 'missing-conditions' ? 'A is now slow' : 'A is now missing'),
      ).toBeInTheDocument();
      expect(f.container.querySelectorAll('.chat-line')).toHaveLength(2);
    },
  );
  it('keeps stored sender, unknown fallback, system-without-payload text, timestamp and hidden markers', async () => {
    const f = setupChat('gm', [
      {
        ...rollMessage,
        id: 'stored',
        kind: 'text',
        roll: null,
        body: 'Stored sender',
        sender_name: '  Alice ',
        visibility: 'gm',
      },
      {
        ...systemMessage,
        id: 'unknown',
        kind: 'system',
        system: null,
        body: 'Fallback text',
        sender_name: '',
        at_ms: null,
      },
    ]);
    await screen.findByText('Stored sender');
    const lines = f.container.querySelectorAll('.chat-line');
    expect(lines[0]?.querySelector('strong')).toHaveTextContent('Alice');
    expect(lines[0]?.querySelector('.avatar')).toHaveTextContent('A');
    expect(lines[0]).toHaveAttribute('data-hidden', 'true');
    expect(lines[0]?.querySelector('time')).toHaveTextContent(
      new Date(rollMessage.at_ms ?? 0).toLocaleTimeString([], {
        hour: '2-digit',
        minute: '2-digit',
      }),
    );
    expect(lines[1]).toHaveAttribute('data-kind', 'system');
    expect(lines[1]).toHaveAttribute('data-hidden', 'false');
    expect(screen.getByText('Unknown')).toBeInTheDocument();
    expect(screen.getByText('Fallback text')).toBeInTheDocument();
    expect(lines[1]?.querySelector('time')).toBeEmptyDOMElement();
  });
  it('shows negative and positive terms, dropped dice, constant notation and original typed expression', async () => {
    const roll = structuredClone(rollMessage.roll);
    if (!roll) throw Error('missing roll');
    roll.terms.unshift({ negative: true, notation: '2', subtotal: -2, dice: [] });
    roll.total = 18;
    const f = setupChat('gm', [{ ...rollMessage, roll }]);
    await screen.findByLabelText('Total');
    expect(f.container.querySelector('.roll')).toHaveAttribute('title', rollMessage.body);
    expect([...f.container.querySelectorAll('.op')].map((el) => el.textContent)).toEqual([
      '−',
      '+',
      '+',
    ]);
    expect(
      [...f.container.querySelectorAll('.die')].map((el) => [
        el.textContent,
        el.getAttribute('data-kept'),
      ]),
    ).toEqual([
      ['17', 'true'],
      ['4', 'false'],
    ]);
    expect([...f.container.querySelectorAll('.roll-const')].map((el) => el.textContent)).toEqual([
      '2',
      '3',
    ]);
    expect(screen.getByLabelText('Total')).toHaveTextContent('18');
  });
});

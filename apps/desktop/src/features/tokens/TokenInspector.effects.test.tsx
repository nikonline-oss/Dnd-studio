import { mountInspector, token } from './tokenInspectorTestSetup';
import { act, cleanup, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TokenInspector } from './TokenInspector';
import type { EffectDuration, PluginDto, TokenEffectDto } from '@/shared/ipc/client';
import i18n from '@/shared/i18n';

const now = 1_800_000_000_000;
const effect: TokenEffectDto = {
  id: 'e1',
  token: token.id,
  label: 'Glow',
  condition: 'burn',
  resource: null,
  dice: null,
  heal: false,
  duration: { type: 'rounds', remaining: 3 },
  version: 6,
};
const plugin: PluginDto = {
  id: 'system',
  version: '1.0.0',
  kind: 'system',
  name: 'System',
  license: 'MIT',
  attribution: null,
  archive_sha256: 'a'.repeat(64),
  system: {
    sheet_schema: {},
    sheet_layout: {},
    computed: {},
    initiative: '1d6',
    resources: [],
    health_thresholds: [],
    rolls: [],
    conditions: [{ id: 'burn', label: { en: 'Burning', ru: 'Горит' } }],
  },
};
function setup(
  effects = [effect],
  role: 'gm' | 'player' = 'gm',
  fields = ['effects', 'conditions'] as const,
) {
  return mountInspector(<TokenInspector />, {
    role,
    fields: [...fields],
    extra: {
      effects,
      system_plugin: plugin.id,
      plugins: [plugin],
      campaign: { name: 'C', description: '', version: 1, game_clock: { seconds: 10, version: 1 } },
    },
  });
}
afterEach(async () => {
  cleanup();
  vi.useRealTimers();
  await i18n.changeLanguage('en');
});
describe('token effects and time', () => {
  const cases: [EffectDuration, string][] = [
    [{ type: 'rounds', remaining: 3 }, '3 rounds left'],
    [{ type: 'turns', remaining: 2 }, '2 turns left'],
    [{ type: 'game_time', until: 15 }, '5 game seconds remaining'],
    [{ type: 'turn_end', combat: 'combat', turn: 'turn', round: 2 }, 'Until the current turn ends'],
    [{ type: 'real_time', until_ts: now + 60_001 }, '2 min left'],
  ];
  it.each(cases)('shows duration %j and cleans its own interval', async (duration, text) => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    vi.setSystemTime(now);
    const f = setup([{ ...effect, duration }]);
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(vi.getTimerCount()).toBe(1);
    f.unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
  it('ticks at 30 seconds, uses ceil and clamps expired minutes to zero', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    vi.setSystemTime(now);
    setup([{ ...effect, duration: { type: 'real_time', until_ts: now + 60_001 } }]);
    await screen.findByText('2 min left');
    act(() => {
      vi.advanceTimersByTime(29_999);
    });
    expect(screen.getByText('2 min left')).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.getByText('1 min left')).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(screen.getByText('0 min left')).toBeInTheDocument();
  });
  it('updates game time from snapshot without substituting wall time', async () => {
    const f = setup([{ ...effect, duration: { type: 'game_time', until: 15 } }]);
    await screen.findByText('5 game seconds remaining');
    act(() => {
      f.replaceSnapshot({
        ...f.snapshot(),
        campaign: { ...f.snapshot().campaign, game_clock: { seconds: 20, version: 2 } },
      });
    });
    expect(await screen.findByText('0 game seconds remaining')).toBeInTheDocument();
  });
  it('localizes known conditions and keeps the raw id fallback', async () => {
    setup([effect, { ...effect, id: 'e2', label: 'Other', condition: 'missing' }]);
    await screen.findByText('Burning');
    expect(screen.getByText('missing')).toBeInTheDocument();
    await act(async () => {
      await i18n.changeLanguage('ru');
    });
    expect(screen.getByText('Горит')).toBeInTheDocument();
    expect(screen.getByText('missing')).toBeInTheDocument();
  });
  it('keeps removal pending isolated per effect and separate from the token form', async () => {
    const f = setup([effect, { ...effect, id: 'e2', label: 'Other', version: 9 }]);
    let complete: (value: unknown) => void = () => {};
    f.respondWith(
      () =>
        new Promise((resolve) => {
          complete = resolve;
        }),
    );
    const first = (await screen.findByText('Glow')).closest('li');
    const second = screen.getByText('Other').closest('li');
    if (!first || !second) throw new Error('No effect row');
    await userEvent.click(within(first).getByRole('button', { name: 'Remove the effect' }));
    await waitFor(() => {
      expect(within(first).getByRole('button')).toBeDisabled();
    });
    expect(within(second).getByRole('button')).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Delete' })).toBeEnabled();
    expect(f.sent[0]).toMatchObject({
      expected_version: 6,
      intent: { kind: 'remove_token_effect', id: 'e1' },
    });
    act(() => {
      complete({ status: 'accepted', seq: 2 });
    });
    await waitFor(() => {
      expect(within(first).getByRole('button')).toBeEnabled();
    });
  });
  it('does not offer effect removal to a player', async () => {
    setup([effect], 'player');
    await screen.findByText('Glow');
    expect(screen.queryByRole('button', { name: 'Remove the effect' })).not.toBeInTheDocument();
  });
});

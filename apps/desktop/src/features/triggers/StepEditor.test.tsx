import { fireEvent, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { setupStep, stepSnapshot } from './stepTestSetup';
import type { Snapshot } from '@/shared/ipc/client';

vi.mock('@/shared/game/useGame', () => ({
  useSnapshotSelect: <T,>(select: (snapshot: Snapshot) => T) => select(stepSnapshot),
}));

const options = (element: HTMLElement) =>
  [...element.querySelectorAll('option')].map((o) => o.value);

describe('Step action contracts', () => {
  it('switches action defaults without dropping the step condition or leaking fields', async () => {
    const { last } = setupStep({ type: 'chat', text: 'Before', gm_only: true });
    await userEvent.selectOptions(
      screen.getByRole('combobox', { name: 'Action' }),
      'change_resource',
    );
    expect(last()).toEqual({
      when: '@roll > 1',
      action: {
        type: 'change_resource',
        resource: 'hp',
        dice: '1d6',
        heal: false,
        target: { type: 'activator' },
        attack: null,
        manual: false,
      },
    });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Change' }), 'heal');
    await userEvent.click(screen.getByRole('checkbox', { name: 'Attack roll first' }));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Players roll it themselves' }));
    const dice = screen.getByRole('textbox', { name: 'Attack dice' });
    await userEvent.clear(dice);
    await userEvent.type(dice, '1d20 + 2');
    expect(dice).toHaveFocus();
    expect(last()?.action).toMatchObject({
      heal: true,
      manual: true,
      attack: { dice: '1d20 + 2', hit: '@total >= @ac' },
    });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Action' }), 'chat');
    expect(last()).toEqual({
      when: '@roll > 1',
      action: { type: 'chat', text: '', gm_only: false },
    });
    fireEvent.change(screen.getByRole('textbox', { name: 'If' }), { target: { value: '   ' } });
    expect(last()?.when).toBeNull();
  });

  it('retains the selected zone outside bound maps but excludes other unrelated zones', async () => {
    const { last } = setupStep({
      type: 'change_resource',
      resource: 'hp',
      dice: '1d6',
      heal: false,
      target: { type: 'zone', id: 'chosen' },
      attack: null,
      manual: false,
    });
    expect(options(screen.getByRole('combobox', { name: 'Zone' }))).toEqual([
      '',
      'chosen',
      'bound',
    ]);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Target' }), 'map');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Target' }), 'zone');
    expect(last()?.action).toMatchObject({ target: { type: 'zone', id: 'bound' } });
  });

  it.each(['play_sound', 'play_sting'] as const)(
    '%s keeps sorted audio choices and zero volume',
    async (type) => {
      const { last } = setupStep(
        type === 'play_sound'
          ? { type, asset: '', volume: 80, looped: true }
          : { type, asset: '', volume: 80 },
      );
      const sounds = screen.getByRole('combobox', { name: 'Sound' });
      expect(options(sounds)).toEqual(['', 'a', 'z']);
      expect(sounds.querySelector('option')).toBeDisabled();
      await userEvent.selectOptions(sounds, 'a');
      fireEvent.change(screen.getByRole('slider', { name: 'Volume' }), { target: { value: '0' } });
      expect(last()).toEqual({
        when: '@roll > 1',
        action:
          type === 'play_sound'
            ? { type, asset: 'a', volume: 0, looped: true }
            : { type, asset: 'a', volume: 0 },
      });
      expect(stepSnapshot.assets.map((a) => a.id)).toEqual(['z', 'a', 'i']);
    },
  );

  it('uses null to stop all sounds while preserving the step condition', async () => {
    const { last } = setupStep({ type: 'stop_sound', asset: null });
    const sounds = screen.getByRole('combobox', { name: 'Sound' });
    expect(sounds.querySelector('option')).toBeEnabled();
    await userEvent.selectOptions(sounds, 'z');
    await userEvent.selectOptions(sounds, '');
    expect(last()).toEqual({ when: '@roll > 1', action: { type: 'stop_sound', asset: null } });
  });

  it.each(['add_condition', 'remove_condition'] as const)(
    '%s has required condition choices without an empty effect option',
    async (type) => {
      const { last } = setupStep({ type, condition: 'stunned' });
      const conditions = screen.getByRole('combobox', { name: 'Conditions' });
      expect(options(conditions)).toEqual(['stunned', 'prone']);
      await userEvent.selectOptions(conditions, 'prone');
      expect(last()).toEqual({ when: '@roll > 1', action: { type, condition: 'prone' } });
    },
  );

  it('keeps optional condition and recurring resource pairs separate from duration', async () => {
    const { last } = setupStep({
      type: 'apply_effect',
      label: 'Burn',
      condition: 'stunned',
      resource: null,
      dice: null,
      heal: false,
      duration: { type: 'rounds', rounds: 3 },
    });
    const conditions = screen.getByRole('combobox', { name: 'Conditions' });
    expect(options(conditions)).toEqual(['', 'stunned', 'prone']);
    await userEvent.selectOptions(conditions, '');
    await userEvent.click(
      screen.getByRole('checkbox', { name: 'Change a resource at the start of each of its turns' }),
    );
    expect(last()?.action).toMatchObject({ condition: null, resource: 'hp', dice: '1d6' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Resource' }), 'mp');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Change' }), 'heal');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Duration' }), 'game_time');
    expect(screen.getByRole('spinbutton', { name: 'Game seconds' })).toHaveValue(600);
    fireEvent.change(screen.getByRole('spinbutton', { name: 'Game seconds' }), {
      target: { value: '2.6' },
    });
    expect(last()?.action).toMatchObject({
      condition: null,
      resource: 'mp',
      dice: '1d6',
      heal: true,
      duration: { type: 'game_time', seconds: 3 },
    });
    await userEvent.click(
      screen.getByRole('checkbox', { name: 'Change a resource at the start of each of its turns' }),
    );
    expect(last()?.action).toMatchObject({
      resource: null,
      dice: null,
      duration: { type: 'game_time', seconds: 3 },
    });
    expect(last()?.when).toBe('@roll > 1');
  });

  it.each([
    ['rounds', 'Rounds', 'rounds', 3, 100],
    ['turns', 'Its turns', 'turns', 3, 100],
    ['game_time', 'Game seconds', 'seconds', 600, 604800],
    ['real_time', 'Minutes', 'minutes', 60, 10080],
  ] as const)(
    'preserves the %s duration unit, default and numeric bounds',
    async (type, label, key, initial, max) => {
      const { last } = setupStep({
        type: 'apply_effect',
        label: 'Effect',
        condition: null,
        resource: null,
        dice: null,
        heal: false,
        duration: { type: 'rounds', rounds: 7 },
      });
      await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Duration' }), type);
      const span = screen.getByRole('spinbutton', { name: label });
      expect(span).toHaveValue(initial);
      expect(span).toHaveAttribute('max', String(max));
      fireEvent.change(span, { target: { value: '2.6' } });
      expect(last()?.action).toMatchObject({ duration: { type, [key]: 3 } });
    },
  );

  it('converts plugin coordinates from CSS pixels without changing source and target', () => {
    const { last } = setupStep({
      type: 'plugin_action',
      action: 'strike',
      source: 's',
      target: 't',
      x: 32,
      y: 48,
    });
    const x = screen.getByRole('spinbutton', { name: 'X' });
    expect(x).toHaveValue(2);
    x.focus();
    fireEvent.change(x, { target: { value: '1.3' } });
    expect(x).toHaveFocus();
    expect(last()).toEqual({
      when: '@roll > 1',
      action: { type: 'plugin_action', action: 'strike', source: 's', target: 't', x: 21, y: 48 },
    });
  });

  it('rounds spawn point coordinates without applying the plugin conversion', async () => {
    const { last } = setupStep({
      type: 'spawn_tokens',
      character: 'c',
      count: 1,
      placement: { type: 'point', x: 32, y: 48 },
    });
    const x = screen.getByRole('spinbutton', { name: 'X' });
    expect(x).toHaveValue(32);
    fireEvent.change(x, { target: { value: '2.6' } });
    fireEvent.change(screen.getByRole('spinbutton', { name: 'How many' }), {
      target: { value: '2.6' },
    });
    expect(last()?.action).toMatchObject({
      character: 'c',
      count: 3,
      placement: { type: 'point', x: 3, y: 48 },
    });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Where' }), 'zone');
    expect(last()?.action).toMatchObject({ placement: { type: 'zone', id: '' } });
  });
});

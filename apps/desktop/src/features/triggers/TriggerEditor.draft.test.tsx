import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { setupTriggerEditor } from './triggerEditorTestSetup';
import type { ZoneDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

afterEach(() => {
  useSelection.getState().reset();
});

async function rename(value: string) {
  const input = await screen.findByRole('textbox', { name: 'Trigger name' });
  await userEvent.clear(input);
  await userEvent.type(input, value);
  return input;
}

const zone = (id: string, mapId: string): ZoneDto => ({
  id,
  map_id: mapId,
  name: id,
  color: 0,
  label: null,
  shape: { type: 'rect', x: 0, y: 0, width: 16, height: 16 },
  version: 1,
});

describe('Trigger draft lifecycle', () => {
  it('discards data without resetting the local map selector mode', async () => {
    setupTriggerEditor();
    await userEvent.click(await screen.findByRole('radio', { name: 'One map' }));
    expect(screen.getByRole('combobox', { name: 'Map' })).toHaveValue('map-a');
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    await userEvent.click(screen.getByRole('button', { name: 'Discard changes' }));
    expect(screen.getByRole('radio', { name: 'One map' })).toBeChecked();
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    await userEvent.click(screen.getByRole('radio', { name: 'Several maps' }));
    expect(screen.getByRole('checkbox', { name: 'Crypt' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Tower' })).toBeChecked();
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('starts a fresh draft and map mode on a new authoritative version', async () => {
    const { updateSnapshot } = setupTriggerEditor();
    await rename('Unsaved local');
    await userEvent.click(screen.getByRole('button', { name: 'Add a step' }));
    act(() => {
      updateSnapshot((current) => ({
        ...current,
        triggers: current.triggers.map((trigger) => ({
          ...trigger,
          version: 4,
          definition: { ...trigger.definition, name: 'Remote name', map_ids: ['map-a'] },
        })),
      }));
    });
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Trigger name' })).toHaveValue('Remote name');
    });
    expect(screen.getByRole('radio', { name: 'One map' })).toBeChecked();
    expect(screen.getByRole('combobox', { name: 'Map' })).toHaveValue('map-a');
    expect(screen.getAllByRole('textbox', { name: 'Text' })).toHaveLength(1);
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('keeps the draft after rejection and clears the edit error when input changes', async () => {
    const { sent } = setupTriggerEditor('gm', true);
    const name = await rename('Kept name');
    expect(screen.getByRole('button', { name: 'Run' })).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText(/Your draft has been kept/)).toBeInTheDocument();
    expect(name).toHaveValue('Kept name');
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    expect(sent[0]).toMatchObject({
      expected_version: 3,
      intent: { kind: 'update_trigger', definition: { name: 'Kept name' } },
    });
    await userEvent.type(name, '!');
    await waitFor(() => {
      expect(screen.queryByText(/Your draft has been kept/)).not.toBeInTheDocument();
    });
    expect(name).toHaveFocus();
  });

  it('blocks duplicate form submission while the first save is pending', async () => {
    let finish = () => {};
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const { sent } = setupTriggerEditor('gm', false, false, {
      onSubmit: () => pending.then(() => ({ status: 'accepted', seq: 2 })),
    });
    const name = await rename('Pending save');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    });
    expect(name).toBeDisabled();
    fireEvent.submit(screen.getByRole('form', { name: 'Alarm' }));
    expect(sent).toHaveLength(1);
    await act(async () => {
      finish();
      await pending;
    });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    });
    expect(name).toHaveValue('Pending save');
    expect(sent).toHaveLength(1);
  });

  it('reorders and removes steps before saving their complete values', async () => {
    const { sent } = setupTriggerEditor();
    await screen.findByRole('form', { name: 'Alarm' });
    await userEvent.click(screen.getByRole('button', { name: 'Add a step' }));
    const texts = screen.getAllByRole('textbox', { name: 'Text' });
    await userEvent.type(texts[1] as HTMLElement, 'Second step');
    await userEvent.click(
      within(screen.getByRole('listitem', { name: 'Step 1' })).getByRole('button', {
        name: 'Down',
      }),
    );
    expect(screen.getAllByRole('textbox', { name: 'Text' })[0]).toHaveValue('Second step');
    await userEvent.click(
      within(screen.getByRole('listitem', { name: 'Step 2' })).getByRole('button', {
        name: 'Remove step',
      }),
    );
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 3,
      intent: {
        kind: 'update_trigger',
        definition: {
          steps: [{ when: null, action: { type: 'chat', text: 'Second step', gm_only: false } }],
        },
      },
    });
  });

  it('keeps the current event zone outside bound maps without showing unrelated zones', async () => {
    const { updateSnapshot } = setupTriggerEditor();
    await screen.findByRole('form', { name: 'Alarm' });
    act(() => {
      updateSnapshot((current) => ({
        ...current,
        zones: [
          zone('bound', 'map-a'),
          zone('chosen', 'other-map'),
          zone('unrelated', 'other-map'),
        ],
        triggers: current.triggers.map((trigger) => ({
          ...trigger,
          version: 4,
          definition: {
            ...trigger.definition,
            map_ids: ['map-a'],
            event: { type: 'token_entered_zone', zone: 'chosen' },
          },
        })),
      }));
    });
    const select = await screen.findByRole('combobox', { name: 'Zone name' });
    expect(select).toHaveValue('chosen');
    expect(select).toHaveAttribute('aria-invalid', 'false');
    expect([...select.querySelectorAll('option')].map((o) => o.value)).toEqual([
      '',
      'bound',
      'chosen',
    ]);
    await userEvent.selectOptions(select, 'bound');
    expect([...select.querySelectorAll('option')].map((o) => o.value)).toEqual(['', 'bound']);
  });

  it('retains confirmation and the open tab on rejection, closing the tab only on success', async () => {
    let attempts = 0;
    const { sent } = setupTriggerEditor('gm', false, false, {
      onSubmit: () =>
        ++attempts === 1
          ? { status: 'rejected', reason: { code: 'invalid', field: 'condition' } }
          : { status: 'accepted', seq: 2 },
    });
    useSelection.getState().openTrigger('trigger');
    await userEvent.click(await screen.findByRole('button', { name: 'Delete trigger' }));
    let dialog = screen.getByRole('alertdialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    await screen.findByText(/Your draft has been kept/);
    expect(useSelection.getState().active).toEqual({ kind: 'trigger', id: 'trigger' });
    dialog = screen.getByRole('alertdialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(useSelection.getState().active).toBeNull();
    });
    expect(sent).toHaveLength(2);
    expect(sent.every((e) => e.expected_version === 3 && e.intent.kind === 'delete_trigger')).toBe(
      true,
    );
  });

  it('deduplicates picked tokens and returns to an unrestricted scope after removal', async () => {
    const { sent, updateSnapshot } = setupTriggerEditor();
    await screen.findByRole('form', { name: 'Alarm' });
    act(() => {
      updateSnapshot((current) => ({
        ...current,
        tokens: [
          {
            id: 'tok',
            map_id: 'map-a',
            character_id: null,
            asset_id: null,
            name: 'Marker',
            x: 0,
            y: 0,
            scale: 1,
            rotation: 0,
            layer: 'tokens',
            visible: true,
            version: 1,
          },
        ],
      }));
    });
    for (let i = 0; i < 2; i++) {
      await userEvent.click(screen.getByRole('button', { name: 'Pick: Add a token' }));
      await userEvent.dblClick(screen.getByRole('option', { name: /Marker/ }));
    }
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'update_trigger',
        definition: { tokens: ['tok'] },
      });
    });
    await userEvent.click(screen.getByRole('button', { name: 'Remove Marker' }));
    expect(screen.getByText('Any character token')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('uses null for a blank condition and preserves spaces in a nonblank expression', async () => {
    const { sent } = setupTriggerEditor();
    const condition = await screen.findByRole('textbox', { name: 'Condition' });
    fireEvent.change(condition, { target: { value: '   ' } });
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    fireEvent.change(condition, { target: { value: ' @roll > 1 ' } });
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'update_trigger',
        definition: { condition: ' @roll > 1 ' },
      });
    });
  });
});

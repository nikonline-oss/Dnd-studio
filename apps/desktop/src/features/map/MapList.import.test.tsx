import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { deferred, setupMapList } from './mapListTestSetup';
import type { MapImported } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';
afterEach(() => {
  useSelection.getState().reset();
  useToast.setState({ message: null });
});

describe('map list import mutation', () => {
  it.each([false, true])(
    'opens imported map and toasts only downscaled=%s after opening',
    async (downscaled) => {
      const gate = deferred<MapImported | null>();
      const f = await setupMapList({ importResponse: () => gate.promise });
      const order: string[] = [];
      const unsubSelect = useSelection.subscribe((state, old) => {
        if (state.mapId !== old.mapId) order.push('open');
      });
      const unsubToast = useToast.subscribe((state, old) => {
        if (state.serial !== old.serial) order.push('toast');
      });
      try {
        await userEvent.click(screen.getByRole('button', { name: 'Import image…' }));
        expect(useSelection.getState().mapId).toBeNull();
        await act(async () => {
          gate.resolve({
            map_id: 'imported',
            downscaled,
            source_width: 20000,
            source_height: 9000,
          });
          await gate.promise;
        });
        await waitFor(() => {
          expect(useSelection.getState().mapId).toBe('imported');
        });
        expect(order).toEqual(downscaled ? ['open', 'toast'] : ['open']);
        if (downscaled) expect(useToast.getState().message).toContain('20000×9000');
        expect(f.sent).toHaveLength(0);
      } finally {
        unsubSelect();
        unsubToast();
      }
    },
  );
  it('keeps file-dialog cancellation a no-op', async () => {
    const f = await setupMapList({ imported: null });
    await userEvent.click(screen.getByRole('button', { name: 'Import image…' }));
    await waitFor(() => {
      expect(f.commands).toContain('asset_import_map');
      expect(screen.getByRole('button', { name: 'Import image…' })).toBeEnabled();
    });
    expect(useSelection.getState().mapId).toBeNull();
    expect(useToast.getState().message).toBeNull();
  });
  it('only disables import toolbar while importing, keeps add/menu writes independent', async () => {
    const gate = deferred<MapImported | null>();
    const f = await setupMapList({ importResponse: () => gate.promise });
    await userEvent.click(screen.getByRole('button', { name: 'Import image…' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Import image…' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Add map' })).toBeEnabled();
    fireEvent.contextMenu(screen.getByText('Crypt'));
    expect(screen.getByRole('menuitem', { name: 'Import image…' })).toBeEnabled();
    await userEvent.click(screen.getByRole('menuitem', { name: 'Add map' }));
    expect(f.sent[0]?.intent).toMatchObject({ kind: 'create_map' });
    await act(async () => {
      gate.resolve(null);
      await gate.promise;
    });
  });
  it('keeps import error precedence over a later submit rejection', async () => {
    const f = await setupMapList({
      imported: { error: { kind: 'user', code: 'asset_svg', message: 'svg' } },
      outcome: { status: 'rejected', reason: { code: 'forbidden' } },
    });
    await userEvent.click(screen.getByRole('button', { name: 'Import image…' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('SVG images are not supported');
    await userEvent.click(screen.getByRole('button', { name: 'Add map' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Add map' })).toBeEnabled();
    });
    expect(screen.getByRole('alert')).toHaveTextContent('SVG images are not supported');
    expect(f.sent).toHaveLength(1);
  });
});

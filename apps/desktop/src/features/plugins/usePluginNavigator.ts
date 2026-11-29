import { useMutation, useQuery } from '@tanstack/react-query';
import { useState, type DragEvent, type MouseEvent } from 'react';
import type { PluginMenuTarget, PluginNavigatorCommands } from './pluginNavigatorTypes';
import { useSelection } from '@/shared/state/selection';
import { useSettings } from '@/shared/settings/settings';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useRemote } from '@/shared/game/useRemote';
import { ipc } from '@/shared/ipc/client';

/** Navigator-local data, mutations and interaction state; settings-page permissions stay separate. */
export function usePluginNavigator() {
  const openPlugin = useSelection((s) => s.openPlugin);
  const selectedTheme = useSettings((s) => s.themePluginId);
  const updateSettings = useSettings((s) => s.update);
  const { data: campaign } = useCampaign();
  const remote = useRemote();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const canManage =
    isGm &&
    (remote === null ||
      remote.status.state === 'online' ||
      (remote.hosted && remote.status.state === 'reconnecting'));
  const plugins = useSnapshotSelect((s) => s.plugins) ?? [];
  const system = useSnapshotSelect((s) => s.system_plugin) ?? null;
  const bundled = useQuery({ queryKey: ['pluginBundled'], queryFn: ipc.pluginBundled });
  const submit = useSubmitIntent();
  const installBundled = useMutation({ mutationFn: ipc.pluginInstallBundled });
  const installFile = useMutation({ mutationFn: ipc.pluginInstallFile });
  const installBytes = useMutation({
    mutationFn: ({ name, bytes }: { name: string; bytes: number[] }) =>
      ipc.pluginInstallBytes(name, bytes),
  });
  const notInstalled = (bundled.data ?? []).filter(
    (b) => !plugins.some((p) => p.id === b.id && p.version === b.version),
  );
  const busy =
    submit.isPending || installBundled.isPending || installFile.isPending || installBytes.isPending;
  const [dropping, setDropping] = useState(false);
  const [menu, setMenu] = useState<PluginMenuTarget | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const toDelete = plugins.find((p) => p.id === deleting && p.id !== system);
  const openMenu = (e: MouseEvent, id: string | null, bundled = false) => {
    if ((e.target as HTMLElement).closest('[role="menu"], [role="alertdialog"]')) return;
    e.preventDefault();
    e.stopPropagation();
    setMenu({ x: e.clientX, y: e.clientY, id, bundled });
  };

  const commands: PluginNavigatorCommands = {
    setSystem: (id) => {
      submit.mutate({ intent: { kind: 'set_system_plugin', id } });
    },
    uninstall: (id) => {
      submit.mutate({ intent: { kind: 'uninstall_plugin', id } });
    },
    togglePalette: (id) => {
      updateSettings({ themePluginId: selectedTheme === id ? null : id });
    },
  };

  const onDragOver = (e: DragEvent<HTMLDivElement>) => {
    // Files dropped from outside arrive as HTML File objects (dragDropEnabled is off).
    if (!canManage || !e.dataTransfer.types.includes('Files')) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    setDropping(true);
  };

  const onDragLeave = (e: DragEvent<HTMLDivElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropping(false);
  };

  const onDrop = (e: DragEvent<HTMLDivElement>) => {
    setDropping(false);
    if (!canManage) return;
    e.preventDefault();
    const file = Array.from(e.dataTransfer.files).find((f) =>
      f.name.toLowerCase().endsWith('.dndplugin'),
    );
    if (!file) return;
    void file.arrayBuffer().then((buffer) => {
      installBytes.mutate({ name: file.name, bytes: Array.from(new Uint8Array(buffer)) });
    });
  };

  return {
    openPlugin,
    selectedTheme,
    isGm,
    canManage,
    plugins,
    system,
    bundled,
    submit,
    installBundled,
    installFile,
    installBytes,
    notInstalled,
    busy,
    dropping,
    menu,
    setMenu,
    setDeleting,
    toDelete,
    openMenu,
    commands,
    onDragOver,
    onDragLeave,
    onDrop,
  };
}

export type PluginNavigator = ReturnType<typeof usePluginNavigator>;

export interface PluginMenuTarget {
  x: number;
  y: number;
  id: string | null;
  bundled: boolean;
}

export interface PluginNavigatorCommands {
  setSystem: (id: string) => void;
  uninstall: (id: string) => void;
  togglePalette: (id: string) => void;
}

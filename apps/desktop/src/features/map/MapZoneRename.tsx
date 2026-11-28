import type { Point } from './viewport';

interface Props {
  name: string;
  label: string;
  position: Point;
  onRename: (name: string) => void;
  onCancel: () => void;
}

export function MapZoneRename({ name, label, position, onRename, onCancel }: Props) {
  return (
    <input
      className="zone-rename"
      aria-label={label}
      style={{ left: position.x, top: position.y }}
      defaultValue={name}
      maxLength={200}
      autoFocus
      onFocus={(e) => {
        e.currentTarget.select();
      }}
      onKeyDown={(e) => {
        // Both end in blur, so the name is sent once.
        if (e.key === 'Escape') e.currentTarget.dataset.cancelled = 'true';
        if (e.key === 'Enter' || e.key === 'Escape') e.currentTarget.blur();
      }}
      onBlur={(e) => {
        if (e.currentTarget.dataset.cancelled) onCancel();
        else onRename(e.currentTarget.value);
      }}
    />
  );
}

import { useTranslation } from 'react-i18next';
import type { AssetDto } from '@/shared/ipc/client';

/** The action form decides whether empty means all sounds or a missing required asset. */
export function AudioAssetField({
  assets,
  value,
  onChange,
  allSounds = false,
}: {
  assets: readonly AssetDto[];
  value: string;
  onChange: (asset: string) => void;
  allSounds?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <label className="trigger-field">
      <span>{t('sounds.sound')}</span>
      <select
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
        }}
      >
        <option value="" disabled={!allSounds}>
          {t(allSounds ? 'sounds.allSounds' : 'sounds.choose')}
        </option>
        {assets.map((a) => (
          <option key={a.id} value={a.id}>
            {a.original_name ?? a.sha256.slice(0, 8)}
          </option>
        ))}
      </select>
    </label>
  );
}

export function VolumeField({
  value,
  onChange,
}: {
  value: number;
  onChange: (volume: number) => void;
}) {
  const { t } = useTranslation();
  return (
    <label className="trigger-field">
      <span>{t('sounds.volume')}</span>
      <input
        type="range"
        min={0}
        max={100}
        value={value}
        onChange={(e) => {
          onChange(Number(e.target.value));
        }}
      />
    </label>
  );
}

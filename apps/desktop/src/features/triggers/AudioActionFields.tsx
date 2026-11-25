import { useTranslation } from 'react-i18next';
import type { AssetDto } from '@/shared/ipc/client';
import { AudioAssetField, VolumeField } from './AudioFields';
import type { ActionFieldsProps } from './stepActions';

export function AudioActionFields({
  action,
  onChange: set,
  sounds,
}: ActionFieldsProps<'play_sound' | 'stop_sound' | 'play_sting'> & { sounds: AssetDto[] }) {
  const { t } = useTranslation();
  switch (action.type) {
    case 'play_sound':
      return (
        <>
          <AudioAssetField
            assets={sounds}
            value={action.asset}
            onChange={(asset) => {
              set({ ...action, asset });
            }}
          />
          <VolumeField
            value={action.volume}
            onChange={(volume) => {
              set({ ...action, volume });
            }}
          />
          <label className="inline">
            <input
              type="checkbox"
              checked={action.looped}
              onChange={(e) => {
                set({ ...action, looped: e.target.checked });
              }}
            />
            {t('sounds.loop')}
          </label>
        </>
      );
    case 'stop_sound':
      return (
        <AudioAssetField
          assets={sounds}
          value={action.asset ?? ''}
          onChange={(asset) => {
            set({ ...action, asset: asset || null });
          }}
          allSounds
        />
      );
    case 'play_sting':
      return (
        <>
          <AudioAssetField
            assets={sounds}
            value={action.asset}
            onChange={(asset) => {
              set({ ...action, asset });
            }}
          />
          <VolumeField
            value={action.volume}
            onChange={(volume) => {
              set({ ...action, volume });
            }}
          />
          <p className="muted trigger-hint">{t('triggers.stingHint')}</p>
        </>
      );
    default:
      return null;
  }
}

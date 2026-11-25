import { useTranslation } from 'react-i18next';
import { labelText } from '@/shared/i18n/label';
import type { PluginAction } from '@/shared/ipc/client';
import type { MapActionChoice } from './mapActionLookup';

interface Props {
  choices: MapActionChoice[];
  onChoose: (action: PluginAction) => void;
}

export function MapActionButtons({ choices, onChoose }: Props) {
  const { t, i18n } = useTranslation();
  return (
    <div className="plugin-map-actions">
      {choices.map(({ action, availability }) => (
        <button
          type="button"
          key={action.id}
          disabled={!availability?.enabled}
          title={t(`actions.reason.${availability?.reason ?? 'available'}`)}
          onClick={() => {
            onChoose(action);
          }}
        >
          {labelText(action.label, i18n.language)}
        </button>
      ))}
    </div>
  );
}

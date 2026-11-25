import { useTranslation } from 'react-i18next';
import type { TriggerDef } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import type { TriggerUpdate } from './triggerEditorTypes';

export function TriggerHeader({
  draft,
  canRun,
  update,
}: {
  draft: TriggerDef;
  canRun: boolean;
  update: TriggerUpdate;
}) {
  const { t } = useTranslation();
  return (
    <header className="trigger-header">
      <Icon name="bolt" />
      <input
        className="trigger-name"
        aria-label={t('triggers.name')}
        aria-invalid={!draft.name.trim()}
        aria-describedby="trigger-errors"
        value={draft.name}
        maxLength={200}
        onChange={(e) => {
          update({ name: e.target.value });
        }}
      />
      <label className="inline">
        <input
          type="checkbox"
          checked={draft.enabled}
          onChange={(e) => {
            update({ enabled: e.target.checked });
          }}
        />
        {t('triggers.enabled')}
      </label>
      <label className="inline">
        <input
          type="checkbox"
          checked={draft.once}
          onChange={(e) => {
            update({ once: e.target.checked });
          }}
        />
        {t('triggers.oncePerMap', { defaultValue: 'Once per map' })}
      </label>
      {!canRun && <span className="badge">{t('triggers.fired')}</span>}
    </header>
  );
}

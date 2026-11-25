import type { PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { canFireTrigger, triggerMaps } from '@/shared/game/triggerScope';
import { useSelection } from '@/shared/state/selection';
import { Icon } from '@/shared/ui/Icon';

/** A trigger as a block (GM roles only): what sets it off, what it does, on/off and Run. */
export function TriggerCard({ triggerId }: { triggerId: string }) {
  const { t } = useTranslation();
  const trigger = useSnapshotSelect((s) => s.triggers.find((tr) => tr.id === triggerId));
  const submit = useSubmitIntent();
  const openTrigger = useSelection((s) => s.openTrigger);
  const { data: campaign } = useCampaign();
  const zones = useSnapshotSelect((s) => s.zones) ?? [];
  const maps = useSnapshotSelect((s) => s.maps) ?? [];
  if (campaign?.role !== 'gm' && campaign?.role !== 'co_gm') return null;
  if (!trigger) return <p className="muted">{t('boards.unavailable')}</p>;
  const def = trigger.definition;
  const mapIds = triggerMaps(def, zones).filter((id) => maps.some((m) => m.id === id));
  const stop = (e: PointerEvent) => {
    e.stopPropagation();
  };
  return (
    <div
      className="board-trigger"
      data-enabled={def.enabled}
      onDoubleClick={(e) => {
        e.stopPropagation();
        openTrigger(trigger.id);
      }}
    >
      <strong className="board-trigger-name">
        <Icon name="bolt" size={14} />
        {def.name}
      </strong>
      <span className="board-trigger-when">{t(`triggers.events.${def.event.type}`)}</span>
      <span className="muted">
        {mapIds.map((id) => maps.find((m) => m.id === id)?.name).join(', ') ||
          t('triggers.unbound', { defaultValue: 'Choose maps in the editor' })}
      </span>
      <ol className="board-trigger-steps">
        {def.steps.slice(0, 4).map((step, i) => (
          <li key={i}>{t(`triggers.actions.${step.action.type}`)}</li>
        ))}
        {def.steps.length > 4 && <li>…</li>}
      </ol>
      <span className="board-trigger-actions" onPointerDown={stop}>
        <label className="inline">
          <input
            type="checkbox"
            checked={def.enabled}
            disabled={submit.isPending}
            onChange={(e) => {
              submit.mutate({
                intent: {
                  kind: 'update_trigger',
                  id: trigger.id,
                  definition: { ...def, enabled: e.target.checked },
                },
                expectedVersion: trigger.version,
              });
            }}
          />
          {t('triggers.enabled')}
        </label>
        {def.event.type === 'manual' && (
          <button
            type="button"
            disabled={!canFireTrigger(trigger, mapIds) || submit.isPending}
            onClick={() => {
              submit.mutate({ intent: { kind: 'fire_trigger', id: trigger.id, token: null } });
            }}
          >
            {t('triggers.run')}
          </button>
        )}
        <button
          type="button"
          onClick={() => {
            openTrigger(trigger.id);
          }}
        >
          {t('boards.openTrigger')}
        </button>
      </span>
    </div>
  );
}

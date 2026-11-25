import { useTranslation } from 'react-i18next';
import { ElementField } from '@/shared/ui/ElementPicker';
import type { ActionFieldsProps } from './stepActions';

export function SpawnActionFields({ action, onChange: set }: ActionFieldsProps<'spawn_tokens'>) {
  const { t } = useTranslation();
  return (
    <>
      <ElementField
        label={t('triggers.spawnCharacter')}
        kinds={['character']}
        value={action.character ? { kind: 'character', id: action.character } : null}
        onChange={({ id }) => {
          set({ ...action, character: id });
        }}
      />
      <label className="trigger-field">
        <span>{t('triggers.spawnCount')}</span>
        <input
          type="number"
          min={1}
          max={20}
          value={action.count}
          onChange={(e) => {
            const count = Math.round(Number(e.target.value));
            set({ ...action, count: Number.isFinite(count) ? count : 1 });
          }}
        />
      </label>
      <label className="trigger-field">
        <span>{t('triggers.spawnPlacement')}</span>
        <select
          value={action.placement.type}
          onChange={(e) => {
            set({
              ...action,
              placement:
                e.target.value === 'zone'
                  ? { type: 'zone', id: '' }
                  : { type: 'point', x: 0, y: 0 },
            });
          }}
        >
          <option value="point">{t('triggers.placementPoint')}</option>
          <option value="zone">{t('triggers.placementZone')}</option>
        </select>
      </label>
      {action.placement.type === 'point' ? (
        <>
          <label className="trigger-field">
            <span>X</span>
            <input
              type="number"
              value={action.placement.x}
              onChange={(e) => {
                if (action.placement.type !== 'point') return;
                const x = Math.round(Number(e.target.value));
                set({
                  ...action,
                  placement: { ...action.placement, x: Number.isFinite(x) ? x : 0 },
                });
              }}
            />
          </label>
          <label className="trigger-field">
            <span>Y</span>
            <input
              type="number"
              value={action.placement.y}
              onChange={(e) => {
                if (action.placement.type !== 'point') return;
                const y = Math.round(Number(e.target.value));
                set({
                  ...action,
                  placement: { ...action.placement, y: Number.isFinite(y) ? y : 0 },
                });
              }}
            />
          </label>
        </>
      ) : (
        <ElementField
          label={t('triggers.placementZone')}
          kinds={['zone']}
          value={action.placement.id ? { kind: 'zone', id: action.placement.id } : null}
          onChange={({ id }) => {
            if (action.placement.type !== 'zone') return;
            set({ ...action, placement: { type: 'zone', id } });
          }}
        />
      )}
    </>
  );
}

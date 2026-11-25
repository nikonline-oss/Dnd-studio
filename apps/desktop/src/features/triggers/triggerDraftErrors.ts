import type { TFunction } from 'i18next';
import type { Snapshot, TriggerDef } from '@/shared/ipc/client';
import { incompleteSteps } from './validation';

/** UI completeness checks only; the authoritative validation remains in Rust. */
export function triggerDraftErrors(
  draft: TriggerDef,
  snapshot: Snapshot | undefined,
  t: TFunction,
): string[] {
  const maps = snapshot?.maps ?? [];
  const zones = snapshot?.zones ?? [];
  const mapIds = draft.map_ids ?? [];
  const event = draft.event;
  const errors: string[] = [];
  if (!draft.name.trim())
    errors.push(t('triggers.nameRequired', { defaultValue: 'Enter a trigger name.' }));
  if (mapIds.length === 0)
    errors.push(t('triggers.mapsRequired', { defaultValue: 'Select at least one map.' }));
  if (mapIds.some((id) => !maps.some((m) => m.id === id)))
    errors.push(
      t('triggers.mapMissing', { defaultValue: 'Remove unavailable maps from this trigger.' }),
    );
  if (
    (event.type === 'roll_in_zone' || event.type === 'token_entered_zone') &&
    !zones.some((z) => z.id === event.zone)
  )
    errors.push(t('triggers.zoneRequired', { defaultValue: 'Select a zone name.' }));
  if (event.type === 'item_received' && !event.name.trim())
    errors.push(t('triggers.itemRequired', { defaultValue: 'Enter an item name.' }));
  if (draft.steps.length === 0)
    errors.push(t('triggers.stepsRequired', { defaultValue: 'Add at least one action.' }));
  for (const n of snapshot ? incompleteSteps(draft, snapshot) : [])
    errors.push(
      t('triggers.stepIncomplete', {
        n,
        defaultValue: 'Step {{n}}: complete the required action inputs.',
      }),
    );

  return errors;
}

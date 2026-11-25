import type { TriggerEvent } from '@/shared/ipc/client';

export const EVENT_TYPES: TriggerEvent['type'][] = [
  'roll_in_zone',
  'token_entered_zone',
  'manual',
  'item_received',
];

export function newEvent(type: TriggerEvent['type']): TriggerEvent {
  switch (type) {
    case 'roll_in_zone':
      return { type, zone: '', rolls: [] };
    case 'token_entered_zone':
      return { type, zone: '' };
    case 'manual':
      return { type };
    case 'item_received':
      return { type, name: '' };
  }
}

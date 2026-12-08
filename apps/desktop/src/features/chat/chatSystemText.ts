import type { TFunction } from 'i18next';
import type { SystemMessage, SystemRulesDto } from '@/shared/ipc/client';
import { labelText } from '@/shared/i18n/label';
/** The text of a system message; resources and conditions use the system's labels. */
export function systemText(
  message: SystemMessage,
  t: TFunction,
  rules: SystemRulesDto | null | undefined,
  lang: string,
): string {
  switch (message.code) {
    case 'plugin_action_resolved':
      return t(`chat.system.action_${message.outcome}`, { action: labelText(message.label, lang) });
    case 'character_submitted':
    case 'character_approved':
    case 'character_returned':
      return t(`chat.system.${message.code}`, { name: message.name });
    case 'narration':
      return message.text;
    case 'resource_changed': {
      const def = rules?.resources.find((r) => r.id === message.resource);
      return t(message.delta < 0 ? 'chat.system.resource_lost' : 'chat.system.resource_gained', {
        name: message.name,
        resource: def ? labelText(def.label, lang) : message.resource,
        amount: Math.abs(message.delta),
      });
    }
    case 'condition_changed': {
      const def = rules?.conditions?.find((c) => c.id === message.condition);
      return t(message.added ? 'chat.system.condition_added' : 'chat.system.condition_removed', {
        name: message.name,
        condition: def ? labelText(def.label, lang) : message.condition,
      });
    }
    case 'item_given':
      return t('chat.system.item_given', { name: message.name, item: message.item });
    case 'roll_requested':
      return t('chat.system.roll_requested', { name: message.name, label: message.label });
    case 'roll_request_cancelled':
      return t('chat.system.roll_request_cancelled', { name: message.name, label: message.label });
    case 'rolls_collected':
      return t('chat.system.rolls_collected', {
        label: message.label,
        results: message.results
          .map(
            (r) =>
              `${r.name || t('rolls.unknown')}: ${r.total == null ? t('rolls.cancelled') : String(r.total)}`,
          )
          .join(' · '),
      });
  }
}

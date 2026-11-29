import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSubmitIntent } from '@/shared/game/useGame';
import type { CombatantDto } from '@/shared/ipc/client';

/** GM: commits on Enter via blur; the parent version key owns draft reset. */
export function InitiativeInput({ combatant }: { combatant: CombatantDto }) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const [draft, setDraft] = useState(combatant.initiative?.toString() ?? '');

  const commit = () => {
    const text = draft.trim();
    const value = text === '' ? null : Number(text);
    if (value !== null && !Number.isSafeInteger(value)) {
      setDraft(combatant.initiative?.toString() ?? '');
      return;
    }
    if (value === combatant.initiative) return;
    submit.mutate({
      intent: { kind: 'set_initiative', id: combatant.id, initiative: value },
      expectedVersion: combatant.version,
    });
  };

  return (
    <input
      className="init-input"
      inputMode="numeric"
      aria-label={t('initiative.value', { name: combatant.name })}
      placeholder="—"
      value={draft}
      onChange={(e) => {
        setDraft(e.target.value);
      }}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur();
        if (e.key === 'Escape') setDraft(combatant.initiative?.toString() ?? '');
      }}
    />
  );
}

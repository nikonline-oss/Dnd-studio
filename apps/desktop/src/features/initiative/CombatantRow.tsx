import type { TFunction } from 'i18next';
import type { CombatantDto, CombatDto } from '@/shared/ipc/client';
import { tokenCssColor, tokenInitial } from '@/shared/game/tokenLook';
import { ConfirmDelete, IconButton } from '@/shared/ui/IconButton';
import type { InitiativeCommands, InitiativeSubmit } from './initiativeCommands';
import type { InitiativeRoster } from './initiativeRoster';
import { InitiativeInput } from './InitiativeInput';

interface Props {
  c: CombatantDto;
  combat: Pick<CombatDto, 'turn'>;
  roster: Pick<InitiativeRoster, 'owns' | 'isDead'>;
  commands: Pick<InitiativeCommands, 'sequence' | 'roll' | 'remove'>;
  submit: Pick<InitiativeSubmit, 'isPending'>;
  isGm: boolean;
  t: TFunction;
}
export function CombatantRow({ c, combat, roster, commands, submit, isGm, t }: Props) {
  const { owns, isDead } = roster;
  const { sequence, roll, remove } = commands;
  return (
    <li
      key={c.id}
      className="combatant"
      data-current={c.id === combat.turn}
      aria-current={c.id === combat.turn ? 'step' : undefined}
    >
      <span
        className="avatar"
        style={{
          background: tokenCssColor(c.character_id ?? c.token_id ?? c.id),
          color: '#fff',
        }}
        aria-hidden="true"
      >
        {tokenInitial(c.name)}
      </span>
      <span className="row-name">
        {c.name}
        {isDead(c) && ` · ${t('initiative.dead')}`}
      </span>
      {isGm ? (
        <InitiativeInput key={c.version} combatant={c} />
      ) : (
        <span className="init-value">{c.initiative ?? '—'}</span>
      )}
      {(isGm || owns(c)) && (
        <IconButton
          icon="dice"
          label={t('initiative.roll', { name: c.name })}
          disabled={submit.isPending}
          onClick={() => {
            sequence([roll(c)]);
          }}
        />
      )}
      {isGm && (
        <ConfirmDelete
          label={t('initiative.remove', { name: c.name })}
          disabled={submit.isPending}
          onConfirm={() => {
            remove(c);
          }}
        />
      )}
    </li>
  );
}

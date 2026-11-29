import type { TFunction } from 'i18next';
import type { CombatDto } from '@/shared/ipc/client';
import { ConfirmButton, IconButton } from '@/shared/ui/IconButton';
import type { InitiativeCommands, InitiativeSubmit } from './initiativeCommands';
import type { InitiativeRoster } from './initiativeRoster';
import { NextTurnButton } from './NextTurnButton';

interface Props {
  combat: CombatDto;
  roster: Pick<InitiativeRoster, 'members' | 'current' | 'canPassTurn' | 'unrolled' | 'order'>;
  missing: ReturnType<InitiativeCommands['newcomers']>;
  commands: Pick<InitiativeCommands, 'sequence' | 'addAll' | 'roll' | 'end'>;
  submit: Pick<InitiativeSubmit, 'isPending'>;
  isGm: boolean;
  t: TFunction;
}
export function InitiativeHeader({ combat, roster, missing, commands, submit, isGm, t }: Props) {
  const { members, current, canPassTurn, unrolled, order } = roster;
  const { sequence, addAll, roll, end } = commands;
  return (
    <header className="initiative-header">
      <span className="round">{t('initiative.round', { round: combat.round })}</span>
      <span className="muted turn-of">
        {current ? t('initiative.turnOf', { name: current.name }) : t('initiative.notStarted')}
      </span>
      <span className="spacer" />
      {isGm && unrolled.length > 0 && (
        <IconButton
          icon="dice"
          label={t('initiative.rollAll')}
          variant="default"
          disabled={submit.isPending}
          onClick={() => {
            sequence(unrolled.map(roll));
          }}
        >
          {t('initiative.rollAll')}
        </IconButton>
      )}
      {isGm && missing.length > 0 && (
        <IconButton
          icon="plus"
          label={t('initiative.addTokens', { count: missing.length })}
          variant="default"
          disabled={submit.isPending}
          onClick={() => {
            sequence(addAll(combat.id, members));
          }}
        >
          {t('initiative.addTokens', { count: missing.length })}
        </IconButton>
      )}
      {isGm && (
        <ConfirmButton
          icon="x"
          label={t('initiative.end')}
          confirmLabel={t('initiative.confirmEnd')}
          disabled={submit.isPending}
          onConfirm={() => {
            end(combat);
          }}
        />
      )}
      {canPassTurn && (
        <NextTurnButton combat={combat} disabled={submit.isPending || order.length === 0} />
      )}
    </header>
  );
}

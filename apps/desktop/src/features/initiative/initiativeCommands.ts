import type { TFunction } from 'i18next';
import type { CombatantDto, CombatDto, TokenDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { uuidv7 } from '@/shared/ipc/uuid';

export type InitiativeSubmit = ReturnType<typeof useSubmitIntent>;
type InitiativeToken = Pick<TokenDto, 'id' | 'name' | 'layer' | 'character_id'>;
interface Context {
  mapTokens: InitiativeToken[];
  submit: InitiativeSubmit;
  t: TFunction;
}
export function initiativeCommands({ mapTokens, submit, t }: Context) {
  const newcomers = (present: CombatantDto[]) =>
    mapTokens.filter(
      (tok) => tok.layer !== 'background' && !present.some((c) => c.token_id === tok.id),
    );

  /** Runs intents one after another; the first rejection stops and shows in ErrorText. */
  const sequence = (steps: (() => Promise<unknown>)[]) => {
    void steps
      .reduce((previous, step) => previous.then(step), Promise.resolve<unknown>(undefined))
      .catch(() => undefined);
  };

  const addAll = (combatId: string, present: CombatantDto[]) =>
    newcomers(present).map(
      (tok) => () =>
        submit.mutateAsync({
          intent: {
            kind: 'add_combatant',
            id: uuidv7(),
            combat_id: combatId,
            token_id: tok.id,
            character_id: tok.character_id,
            name: tok.name.trim() || t('tokens.newName'),
          },
        }),
    );

  const roll = (c: CombatantDto) => () =>
    submit.mutateAsync({
      intent: { kind: 'roll_initiative', id: c.id },
      expectedVersion: c.version,
    });
  const end = (combat: CombatDto) => {
    submit.mutate({
      intent: { kind: 'end_combat', id: combat.id },
      expectedVersion: combat.version,
    });
  };
  const remove = (c: CombatantDto) => {
    submit.mutate({
      intent: { kind: 'remove_combatant', id: c.id },
      expectedVersion: c.version,
    });
  };
  return { newcomers, sequence, addAll, roll, end, remove };
}
export type InitiativeCommands = ReturnType<typeof initiativeCommands>;

import type { CharacterDto, CharacterRuleView, CombatantDto, CombatDto } from '@/shared/ipc/client';
import { turnOrder } from './turnOrder';

interface Context {
  combatants: CombatantDto[];
  combat: CombatDto;
  characters: CharacterDto[];
  life: CharacterRuleView[] | undefined;
  userId: string;
  isGm: boolean;
}
export function initiativeRoster({ combatants, combat, characters, life, userId, isGm }: Context) {
  const isDead = (c: CombatantDto) =>
    life?.find((v) => v.character === c.character_id)?.life === 'dead';
  const members = turnOrder(combatants, combat.id);
  const order = members.filter(
    (c) => !isDead(c) || characters.find((v) => v.id === c.character_id)?.kind === 'pc',
  );
  const owns = (c: CombatantDto) => ownsCombatant(characters, c, userId);
  const current = order.find((c) => c.id === combat.turn);
  const canPassTurn = isGm || (current !== undefined && owns(current));
  const unrolled = order.filter((c) => c.initiative === null);

  return { members, isDead, order, owns, current, canPassTurn, unrolled };
}
function ownsCombatant(characters: CharacterDto[], c: CombatantDto, userId: string): boolean {
  return (
    c.character_id !== null && characters.find((ch) => ch.id === c.character_id)?.owner === userId
  );
}
export type InitiativeRoster = ReturnType<typeof initiativeRoster>;

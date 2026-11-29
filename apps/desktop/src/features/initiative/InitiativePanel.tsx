import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useShownMap } from '@/shared/game/useShownMap';
import { ErrorText } from '@/shared/ui/ErrorText';
import { initiativeCommands } from './initiativeCommands';
import { initiativeRoster } from './initiativeRoster';
import { InitiativeStart } from './InitiativeStart';
import { InitiativeHeader } from './InitiativeHeader';
import { CombatantRow } from './CombatantRow';

/** Tracker of the shown/scoped map; the core checks each action. */
export function InitiativePanel({ scopeMapId }: { scopeMapId?: string | undefined } = {}) {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();
  const shownMap = useShownMap();
  const scopedMap = useSnapshotSelect((s) => s.maps.find((m) => m.id === scopeMapId));
  const map = scopeMapId ? scopedMap : shownMap;
  const mapId = map?.id;
  // Token positions are left out: a token being dragged does not re-render the tracker.
  const mapTokens = useSnapshotSelect((s) =>
    s.tokens
      .filter((tok) => tok.map_id === mapId)
      .map(({ id, name, layer, character_id }) => ({ id, name, layer, character_id })),
  );
  const combat = useSnapshotSelect((s) => s.combats.find((c) => c.map_id === mapId));
  const combatants = useSnapshotSelect((s) => s.combatants);
  const characters = useSnapshotSelect((s) => s.characters);
  const life = useSnapshotSelect((s) => s.rules_view?.characters ?? []);
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';

  if (!map || !mapTokens || !combatants || !characters || !campaign) {
    return <p className="initiative-empty muted">{t('initiative.noMap')}</p>;
  }

  // Tokens of the map that can fight: not props on the background layer, not already in.
  const commands = initiativeCommands({ mapTokens, submit, t });
  const { newcomers } = commands;

  if (!combat) {
    if (!isGm) return <p className="initiative-empty muted">{t('initiative.noCombat')}</p>;
    const count = newcomers([]).length;
    return <InitiativeStart map={map} count={count} commands={commands} submit={submit} t={t} />;
  }

  const roster = initiativeRoster({
    combatants,
    combat,
    characters,
    life,
    userId: campaign.user_id,
    isGm,
  });
  const { members, order } = roster;
  const missing = newcomers(members);

  return (
    <section className="initiative-panel" aria-label={t('panels.initiative')}>
      <InitiativeHeader
        combat={combat}
        roster={roster}
        missing={missing}
        commands={commands}
        submit={submit}
        isGm={isGm}
        t={t}
      />
      {order.length === 0 && <p className="muted">{t('initiative.empty')}</p>}
      <ol className="combatant-list">
        {order.map((c) => (
          <CombatantRow
            key={c.id}
            c={c}
            combat={combat}
            roster={roster}
            commands={commands}
            submit={submit}
            isGm={isGm}
            t={t}
          />
        ))}
      </ol>
      <ErrorText error={submit.error} />
    </section>
  );
}

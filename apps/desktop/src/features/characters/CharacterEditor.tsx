import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import { useSelection } from '@/shared/state/selection';
import { CharacterEntryEditor } from './CharacterEntryEditor';

export { sheetProblem } from './sheetProblem';

/**
 * A character: name, owner, sheet and status transitions — in the inspector (the selected one) or
 * in a center tab of its own (`characterId`), where the sheet has room. With a system plugin the
 * sheet is the plugin's layout (ADR-0023); the raw JSON stays available to GM roles.
 */
export function CharacterEditor({ characterId }: { characterId?: string } = {}) {
  const { t } = useTranslation();
  const selectedId = useSelection((s) => s.characterId);
  const id = characterId ?? selectedId;
  const character = useSnapshotSelect((s) => s.characters.find((c) => c.id === id));
  if (!character) return <p className="inspector-empty muted">{t('inspector.empty')}</p>;
  // Keyed by character only: a system sheet keeps its tab and focus across saved edits.
  return (
    <CharacterEntryEditor
      key={character.id}
      character={character}
      inTab={characterId !== undefined}
    />
  );
}

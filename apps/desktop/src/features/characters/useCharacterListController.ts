import { useState } from 'react';
import type { CharacterDto, CharacterKind } from '@/shared/ipc/client';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useSelection } from '@/shared/state/selection';

/** Navigator-local state; menus and deletion deliberately retain their captured DTO. */
export function useCharacterListController() {
  const [menu, setMenu] = useState<{ x: number; y: number; character: CharacterDto | null } | null>(
    null,
  );
  const [deleting, setDeleting] = useState<CharacterDto | null>(null);
  const [creating, setCreating] = useState<CharacterKind | null>(null);
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();
  const selectedId = useSelection((s) => (s.inspect === 'character' ? s.characterId : null));
  const selectCharacter = useSelection((s) => s.selectCharacter);
  const characters = useSnapshotSelect((s) => s.characters) ?? [];
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const canCreate = isGm || campaign?.role === 'player';

  const create = (kind: CharacterKind) => {
    if (!campaign) return;
    setCreating(kind);
  };

  return {
    menu,
    setMenu,
    deleting,
    setDeleting,
    creating,
    setCreating,
    campaign,
    submit,
    selectedId,
    selectCharacter,
    characters,
    isGm,
    canCreate,
    create,
  };
}

export type CharacterListController = ReturnType<typeof useCharacterListController>;

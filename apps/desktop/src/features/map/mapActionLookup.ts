import type {
  ActionAvailability,
  CampaignInfo,
  PluginAction,
  RulesView,
  Snapshot,
} from '@/shared/ipc/client';

export interface MapActionChoice {
  action: PluginAction;
  availability: ActionAvailability | undefined;
}

export function tokenActions(
  rules: RulesView | undefined,
  tokenId: string | null | undefined,
): ActionAvailability[] {
  return rules?.tokens?.find((t) => t.token === tokenId)?.actions ?? [];
}

export function mapActionAvailability(
  rules: RulesView | undefined,
  tokenId: string | null | undefined,
  actionId: string | undefined,
): ActionAvailability | undefined {
  return tokenActions(rules, tokenId).find((a) => a.id === actionId);
}

/** Selection controls and an already aimed action deliberately use different token ids. */
export function mapActionChoices(
  snapshot: Snapshot | undefined,
  campaign: CampaignInfo | null | undefined,
  mapId: string | undefined,
  selectedTokenId: string | null,
  isGm: boolean,
) {
  const availability = tokenActions(snapshot?.rules_view, selectedTokenId);
  const plugin = snapshot?.plugins.find((p) => p.id === snapshot.system_plugin);
  const selectedToken = snapshot?.tokens.find(
    (token) => token.id === selectedTokenId && token.map_id === mapId,
  );
  const ownsSelected =
    isGm ||
    (campaign?.role === 'player' &&
      snapshot?.characters.find((c) => c.id === selectedToken?.character_id)?.owner ===
        campaign.user_id);
  const actions = [
    ...(plugin?.system?.mechanics?.actions?.filter(
      (a) =>
        !a.reaction_only &&
        (!a.feature ||
          (plugin.feature_settings?.[a.feature] ??
            plugin.system?.features?.find((f) => f.id === a.feature)?.default_enabled)),
    ) ?? []),
    ...availability.flatMap((a) => (a.sheet_action ? [a.sheet_action.action] : [])),
  ];
  const choices: MapActionChoice[] = actions.map((action) => ({
    action,
    availability: availability.find((a) => a.id === action.id),
  }));
  return { selectedToken, ownsSelected, choices };
}

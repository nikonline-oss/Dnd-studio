import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { tokenCssColor, tokenInitial } from '@/shared/game/tokenLook';
import type { TokenField } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { ErrorText } from '@/shared/ui/ErrorText';
import { TokenInspectorPolicyForm } from './TokenInspectorPolicy';
import { TokenForm } from './TokenForm';
import { TokenEffect } from './TokenEffect';
import { BASE_FIELDS, INSPECTOR_FIELDS } from './tokenInspectorFields';

/** Inspector for the token selected on the map: GM roles change its properties (§5). */
export function TokenInspector() {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const tokenId = useSelection((s) => s.tokenId);
  const selectToken = useSelection((s) => s.selectToken);
  const openCharacter = useSelection((s) => s.openCharacter);
  const submit = useSubmitIntent();
  const token = useSnapshotSelect((s) => s.tokens.find((tok) => tok.id === tokenId));
  // Which rows this recipient may see (ADR-0061); an older server sends none, so fall back to the
  // base policy for players and to everything for GM roles.
  const inspectorFields = useSnapshotSelect(
    (s) => s.token_inspector?.find((v) => v.token === tokenId)?.fields,
  );
  const characters = useSnapshotSelect((s) => s.characters);
  const campaignMeta = useSnapshotSelect((s) => s.campaign);
  const effects = (useSnapshotSelect((s) => s.effects) ?? []).filter((e) => e.token === tokenId);
  const conditions =
    useSnapshotSelect((s) => s.plugins.find((p) => p.id === s.system_plugin)?.system?.conditions) ??
    [];

  if (!token || !characters) return <p className="inspector-empty muted">{t('inspector.empty')}</p>;
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const character = characters.find((c) => c.id === token.character_id);
  const fields = new Set<TokenField>(isGm ? INSPECTOR_FIELDS : (inspectorFields ?? BASE_FIELDS));

  return (
    <div className="inspector-stack">
      <section className="inspector-section">
        <div className="token-head">
          <span
            className="avatar large"
            style={{ background: tokenCssColor(token.character_id ?? token.id), color: '#fff' }}
            aria-hidden="true"
          >
            {tokenInitial(token.name)}
          </span>
          <div>
            <strong>
              {fields.has('name') ? token.name || t('tokens.unnamed') : t('tokens.unknown')}
            </strong>
            {fields.has('character') && (
              <p className="muted">
                {character
                  ? t('tokens.linkedTo', { name: character.name })
                  : t('tokens.noCharacter')}
              </p>
            )}
            {character && fields.has('character') && (
              <button
                className="btn btn-ghost"
                onClick={() => {
                  openCharacter(character.id);
                }}
              >
                {t('tokens.openCharacterSheet')}
              </button>
            )}
            {isGm && token.asset_id && (
              <button
                type="button"
                disabled={submit.isPending}
                onClick={() => {
                  if (token.asset_id)
                    submit.mutate({ intent: { kind: 'show_image', asset_id: token.asset_id } });
                }}
              >
                {t('presentation.show')}
              </button>
            )}
            <ErrorText error={submit.error} />
          </div>
        </div>
        {isGm ? (
          // Remounted on every version so drafts never hide a newer value.
          <TokenForm
            key={`${token.id}:${token.version}`}
            token={token}
            onDeleted={() => {
              selectToken(null);
            }}
          />
        ) : (
          <dl className="properties">
            {fields.has('size') && (
              <>
                <dt>{t('tokens.size')}</dt>
                <dd>{t('tokens.cells', { count: token.scale })}</dd>
              </>
            )}
            {fields.has('disposition') && (
              <>
                <dt>{t('tokens.disposition')}</dt>
                <dd>{t(`tokens.dispositions.${token.disposition ?? 'neutral'}`)}</dd>
              </>
            )}
            {fields.has('position') && (
              <>
                <dt>{t('tokens.position')}</dt>
                <dd>
                  {Math.round(token.x / 16)}, {Math.round(token.y / 16)}
                </dd>
              </>
            )}
          </dl>
        )}
      </section>
      {isGm && campaignMeta && (
        <section className="inspector-section">
          <TokenInspectorPolicyForm
            token={token}
            campaign={campaignMeta}
            effectReveals={[...new Set(effects.flatMap((e) => e.reveal ?? []))]}
          />
        </section>
      )}
      {effects.length > 0 && fields.has('effects') && (
        <section className="inspector-section" aria-label={t('effects.title')}>
          <h3>{t('effects.title')}</h3>
          <ul className="token-effects">
            {effects.map((effect) => (
              <TokenEffect
                key={effect.id}
                effect={effect}
                conditions={fields.has('conditions') ? conditions : []}
                isGm={isGm}
              />
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

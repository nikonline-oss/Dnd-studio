import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSubmitIntent } from '@/shared/game/useGame';
import type { TokenDto, TokenLayer } from '@/shared/ipc/client';
import { ErrorText } from '@/shared/ui/ErrorText';
import { Icon } from '@/shared/ui/Icon';
import { ConfirmDelete } from '@/shared/ui/IconButton';
import { tokenUpdateRequest, type TokenUpdatePatch } from './tokenUpdateRequest';

const LAYERS: TokenLayer[] = ['background', 'tokens', 'gm'];
const DISPOSITIONS = ['neutral', 'ally', 'enemy'] as const;
/** Sizes offered in grid cells; the core accepts any positive scale. */
const SCALES = [0.5, 1, 2, 3, 4];
type Changes = Omit<TokenUpdatePatch, 'inspector'>;

export function TokenForm({ token, onDeleted }: { token: TokenDto; onDeleted: () => void }) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const [name, setName] = useState(token.name);
  const [rotation, setRotation] = useState(String(Math.round(token.rotation)));

  const update = (changes: Changes) => {
    submit.mutate(tokenUpdateRequest(token, changes));
  };

  const scales = SCALES.includes(token.scale)
    ? SCALES
    : [...SCALES, token.scale].sort((a, b) => a - b);

  return (
    <div className="grid-form token-form">
      <label htmlFor="token-name">{t('inspector.name')}</label>
      <input
        id="token-name"
        value={name}
        maxLength={200}
        onChange={(e) => {
          setName(e.target.value);
        }}
        onBlur={() => {
          if (name.trim() !== token.name) update({ name: name.trim() });
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
        }}
      />
      <label htmlFor="token-layer">{t('tokens.layer')}</label>
      <select
        id="token-layer"
        value={token.layer}
        onChange={(e) => {
          update({ layer: e.target.value as TokenLayer });
        }}
      >
        {LAYERS.map((layer) => (
          <option key={layer} value={layer}>
            {t(`tokens.layers.${layer}`)}
          </option>
        ))}
      </select>
      <label htmlFor="token-disposition">{t('tokens.disposition')}</label>
      <select
        id="token-disposition"
        value={token.disposition ?? 'neutral'}
        onChange={(e) => {
          update({ disposition: e.target.value as NonNullable<TokenDto['disposition']> });
        }}
      >
        {DISPOSITIONS.map((disposition) => (
          <option key={disposition} value={disposition}>
            {t(`tokens.dispositions.${disposition}`)}
          </option>
        ))}
      </select>
      <label htmlFor="token-size">{t('tokens.size')}</label>
      <select
        id="token-size"
        value={token.scale}
        onChange={(e) => {
          update({ scale: Number(e.target.value) });
        }}
      >
        {scales.map((scale) => (
          <option key={scale} value={scale}>
            {t('tokens.cells', { count: scale })}
          </option>
        ))}
      </select>
      <label htmlFor="token-rotation">{t('tokens.rotation')}</label>
      <input
        id="token-rotation"
        type="number"
        step={15}
        value={rotation}
        onChange={(e) => {
          setRotation(e.target.value);
        }}
        onBlur={() => {
          const value = Number(rotation);
          if (Number.isFinite(value) && value !== Math.round(token.rotation)) {
            update({ rotation: value });
          }
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
        }}
      />
      <span />
      <label className="inline">
        <input
          type="checkbox"
          checked={token.visible}
          onChange={(e) => {
            update({ visible: e.target.checked });
          }}
        />
        <Icon name={token.visible ? 'eye' : 'eyeOff'} />
        {t('tokens.visibleToPlayers')}
      </label>
      <span />
      <ConfirmDelete
        label={t('tokens.delete')}
        disabled={submit.isPending}
        onConfirm={() => {
          submit.mutate({
            intent: { kind: 'delete_token', id: token.id },
            expectedVersion: token.version,
          });
          onDeleted();
        }}
      />
      <ErrorText error={submit.error} />
    </div>
  );
}

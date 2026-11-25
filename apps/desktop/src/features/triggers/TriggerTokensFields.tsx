import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import { ElementField } from '@/shared/ui/ElementPicker';
import type { TriggerUpdate } from './triggerEditorTypes';

export function TriggerTokensFields({
  tokens,
  update,
}: {
  tokens: string[];
  update: TriggerUpdate;
}) {
  const { t } = useTranslation();
  return (
    <fieldset className="trigger-section">
      <legend>{t('triggers.whoTitle')}</legend>
      <ul className="trigger-tokens">
        {tokens.map((token) => (
          <li key={token}>
            <TokenChip
              id={token}
              onRemove={() => {
                update({ tokens: tokens.filter((x) => x !== token) });
              }}
            />
          </li>
        ))}
      </ul>
      {tokens.length === 0 && <p className="muted">{t('triggers.anyToken')}</p>}
      <ElementField
        label={t('triggers.addToken')}
        kinds={['token']}
        value={null}
        onChange={({ id }) => {
          if (!tokens.includes(id)) update({ tokens: [...tokens, id] });
        }}
      />
    </fieldset>
  );
}

function TokenChip({ id, onRemove }: { id: string; onRemove: () => void }) {
  const { t } = useTranslation();
  const name = useSnapshotSelect((s) => s.tokens.find((tok) => tok.id === id)?.name);
  return (
    <span className="condition-chip">
      {name ?? t('picker.gone')}
      <button type="button" aria-label={t('triggers.removeToken', { name })} onClick={onRemove}>
        ×
      </button>
    </span>
  );
}

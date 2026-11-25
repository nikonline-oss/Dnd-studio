import { useTranslation } from 'react-i18next';
import { labelText } from '@/shared/i18n/label';
import type { Label } from '@/shared/ipc/client';

/** Same rule options, with an optional empty value chosen by the calling form. */
export function RuleSelect({
  label,
  value,
  options,
  onChange,
  emptyLabel,
}: {
  label: string;
  value: string;
  options: readonly { id: string; label: Label }[];
  onChange: (value: string) => void;
  emptyLabel?: string;
}) {
  const { i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  return (
    <label className="trigger-field">
      <span>{label}</span>
      <select
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
        }}
      >
        {emptyLabel !== undefined && <option value="">{emptyLabel}</option>}
        {options.map((o) => (
          <option key={o.id} value={o.id}>
            {labelText(o.label, lang)}
          </option>
        ))}
      </select>
    </label>
  );
}

export function ChangeModeField({
  heal,
  onChange,
}: {
  heal: boolean;
  onChange: (heal: boolean) => void;
}) {
  const { t } = useTranslation();
  return (
    <label className="trigger-field">
      <span>{t('triggers.change')}</span>
      <select
        value={heal ? 'heal' : 'damage'}
        onChange={(e) => {
          onChange(e.target.value === 'heal');
        }}
      >
        <option value="damage">{t('triggers.damage')}</option>
        <option value="heal">{t('triggers.heal')}</option>
      </select>
    </label>
  );
}

export function DiceField({
  value,
  onChange,
}: {
  value: string;
  onChange: (dice: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <label className="trigger-field">
      <span>{t('triggers.dice')}</span>
      <input
        className="mono"
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
        }}
      />
    </label>
  );
}

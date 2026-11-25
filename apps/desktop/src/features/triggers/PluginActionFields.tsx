import { useTranslation } from 'react-i18next';
import { ElementField } from '@/shared/ui/ElementPicker';
import { labelText } from '@/shared/i18n/label';
import type { RuleActionFieldsProps } from './stepActions';

export function PluginActionFields({
  action,
  onChange: set,
  rules,
}: RuleActionFieldsProps<'plugin_action'>) {
  const { t, i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  return (
    <div>
      <p className="muted trigger-hint">{t('triggers.pluginAwaitHint')}</p>
      <label>
        {t('plugins.action')}
        <select
          value={action.action}
          onChange={(e) => {
            set({ ...action, action: e.target.value });
          }}
        >
          {(rules?.mechanics?.actions ?? [])
            .filter((a) => !a.interrupt)
            .map((a) => (
              <option key={a.id} value={a.id}>
                {labelText(a.label, lang)}
              </option>
            ))}
        </select>
      </label>
      <ElementField
        label={t('plugins.actionSource')}
        kinds={['token']}
        value={action.source ? { kind: 'token', id: action.source } : null}
        onChange={({ id }) => {
          set({ ...action, source: id });
        }}
      />
      <ElementField
        label={t('plugins.actionTarget')}
        kinds={['token']}
        value={action.target ? { kind: 'token', id: action.target } : null}
        onChange={({ id }) => {
          set({ ...action, target: id });
        }}
      />
      <label>
        X
        <input
          type="number"
          min="0"
          value={action.x / 16}
          onChange={(e) => {
            set({ ...action, x: Math.round(Number(e.target.value) * 16) });
          }}
        />
      </label>
      <label>
        Y
        <input
          type="number"
          min="0"
          value={action.y / 16}
          onChange={(e) => {
            set({ ...action, y: Math.round(Number(e.target.value) * 16) });
          }}
        />
      </label>
    </div>
  );
}

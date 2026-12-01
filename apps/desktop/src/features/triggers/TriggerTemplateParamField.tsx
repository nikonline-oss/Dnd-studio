import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import { labelText } from '@/shared/i18n/label';
import type { TemplateParam, TemplateParamKind } from '@/shared/ipc/client';
import { ElementField, type ElementKind } from '@/shared/ui/ElementPicker';

const ELEMENT_KINDS: Partial<Record<TemplateParamKind, ElementKind>> = {
  zone: 'zone',
  board_node: 'board_node',
  board: 'board',
  map: 'map',
  journal: 'journal',
  token: 'token',
};

export function TriggerTemplateParamField({
  param,
  value,
  onChange,
}: {
  param: TemplateParam;
  value: string;
  onChange: (value: string) => void;
}) {
  const { i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  const label = labelText(param.label, lang);
  const rules = useSnapshotSelect(
    (s) => s.plugins.find((p) => p.id === s.system_plugin)?.system ?? null,
  );
  const element = ELEMENT_KINDS[param.kind];
  if (element) {
    return (
      <ElementField
        label={label}
        kinds={[element]}
        value={value ? { kind: element, id: value } : null}
        onChange={({ id }) => {
          onChange(id);
        }}
      />
    );
  }
  const options =
    param.kind === 'roll'
      ? rules?.rolls.map((r) => ({ id: r.id, label: r.label }))
      : param.kind === 'resource'
        ? rules?.resources.map((r) => ({ id: r.id, label: r.label }))
        : param.kind === 'condition'
          ? rules?.conditions?.map((c) => ({ id: c.id, label: c.label }))
          : undefined;
  return (
    <label className="trigger-field">
      <span>{label}</span>
      {options ? (
        <select
          value={value}
          onChange={(e) => {
            onChange(e.target.value);
          }}
        >
          <option value="" />
          {options.map((o) => (
            <option key={o.id} value={o.id}>
              {labelText(o.label, lang)}
            </option>
          ))}
        </select>
      ) : (
        <input
          type={param.kind === 'number' ? 'number' : 'text'}
          value={value}
          onChange={(e) => {
            onChange(e.target.value);
          }}
        />
      )}
    </label>
  );
}

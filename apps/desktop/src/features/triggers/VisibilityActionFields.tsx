import { useTranslation } from 'react-i18next';
import type { RevealTarget } from '@/shared/ipc/client';
import { ElementField, type ElementKind } from '@/shared/ui/ElementPicker';
import type { ActionFieldsProps } from './stepActions';

const REVEAL_KINDS: { kind: RevealTarget['kind']; picker: ElementKind }[] = [
  { kind: 'node', picker: 'board_node' },
  { kind: 'board', picker: 'board' },
  { kind: 'map', picker: 'map' },
  { kind: 'journal', picker: 'journal' },
  { kind: 'token', picker: 'token' },
];

export function VisibilityActionFields({
  action,
  onChange: set,
}: ActionFieldsProps<'reveal' | 'set_node_visibility'>) {
  const { t } = useTranslation();
  switch (action.type) {
    case 'reveal':
      return (
        <>
          <label className="trigger-field">
            <span>{t('triggers.revealWhat')}</span>
            <select
              value={action.target.kind}
              onChange={(e) => {
                set({
                  type: 'reveal',
                  target: { kind: e.target.value as RevealTarget['kind'], id: '' },
                });
              }}
            >
              {REVEAL_KINDS.map(({ kind }) => (
                <option key={kind} value={kind}>
                  {t(`triggers.reveal.${kind}`)}
                </option>
              ))}
            </select>
          </label>
          <ElementField
            label={t(`triggers.reveal.${action.target.kind}`)}
            kinds={[
              REVEAL_KINDS.find((k) => k.kind === action.target.kind)?.picker ?? 'board_node',
            ]}
            value={
              action.target.id
                ? {
                    kind:
                      REVEAL_KINDS.find((k) => k.kind === action.target.kind)?.picker ??
                      'board_node',
                    id: action.target.id,
                  }
                : null
            }
            onChange={({ id }) => {
              set({ type: 'reveal', target: { kind: action.target.kind, id } });
            }}
          />
        </>
      );
    case 'set_node_visibility':
      return (
        <>
          <ElementField
            label={t('triggers.reveal.node')}
            kinds={['board_node']}
            value={action.node ? { kind: 'board_node', id: action.node } : null}
            onChange={({ id }) => {
              set({ ...action, node: id });
            }}
          />
          <label className="trigger-field">
            <span>{t('triggers.visibility')}</span>
            <select
              value={action.visibility}
              onChange={(e) => {
                set({ ...action, visibility: e.target.value === 'gm' ? 'gm' : 'players' });
              }}
            >
              <option value="players">{t('boards.shownToPlayers')}</option>
              <option value="gm">{t('boards.gmOnly')}</option>
            </select>
          </label>
        </>
      );
    default:
      return null;
  }
}

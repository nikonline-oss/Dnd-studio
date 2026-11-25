import './TriggerEditor.css';
import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect } from '@/shared/game/useGame';
import { TriggerForm } from './TriggerForm';

/**
 * A trigger in a center tab (ADR-0024): when → who → if → then. The form edits a draft; Save
 * sends it whole, and the core checks every reference and expression.
 */
export function TriggerEditor({ triggerId }: { triggerId: string }) {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const hasCard = useSnapshotSelect((s) =>
    s.board_nodes.some((n) => n.content.type === 'trigger' && n.content.id === triggerId),
  );
  const trigger = useSnapshotSelect((s) => s.triggers.find((tr) => tr.id === triggerId));
  const rules = useSnapshotSelect(
    (s) => s.plugins.find((p) => p.id === s.system_plugin)?.system ?? null,
  );
  if (campaign?.role !== 'gm' && campaign?.role !== 'co_gm') return null;
  if (!hasCard)
    return (
      <p className="muted">
        {t('triggers.attachToBoard', { defaultValue: 'Place this trigger on a board to edit it.' })}
      </p>
    );
  if (!trigger) return <p className="muted">{t('triggers.missing')}</p>;
  // Keyed by version: a saved edit (here or by another GM) starts a fresh draft.
  return <TriggerForm key={trigger.version} trigger={trigger} rules={rules ?? null} />;
}

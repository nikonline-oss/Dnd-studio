import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import type { ChatMessageDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import { systemText } from './chatSystemText';
import { RollView } from './RollView';

export function ChatLine({ message: m }: { message: ChatMessageDto }) {
  const { t, i18n } = useTranslation();
  const rules = useSnapshotSelect(
    (s) => s.plugins.find((p) => p.id === s.system_plugin)?.system ?? null,
  );
  const time =
    m.at_ms === null
      ? ''
      : new Date(m.at_ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (m.kind === 'system' && m.system) {
    return (
      <li className="chat-line" data-kind="system" data-hidden={m.visibility === 'gm'}>
        <Icon name="sparkle" />
        <em>{systemText(m.system, t, rules, i18n.resolvedLanguage ?? i18n.language)}</em>
        <time>{time}</time>
      </li>
    );
  }
  const name = m.sender_name || t('chat.unknownSender');
  return (
    <li className="chat-line" data-kind={m.kind} data-hidden={m.visibility === 'gm'}>
      <span className="avatar" aria-hidden="true">
        {name.trim().charAt(0).toUpperCase()}
      </span>
      <div className="chat-body">
        <div className="chat-head">
          <strong>{name}</strong>
          {m.visibility === 'gm' && (
            <span className="badge" data-status="pending_approval">
              {t('chat.hidden')}
            </span>
          )}
          <time>{time}</time>
        </div>
        {m.roll ? <RollView roll={m.roll} typed={m.body} /> : <p className="chat-text">{m.body}</p>}
      </div>
    </li>
  );
}

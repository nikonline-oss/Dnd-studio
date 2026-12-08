import { useMutation } from '@tanstack/react-query';
import { useEffect, useMemo, useRef, useState, type SyntheticEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { commands, unwrap, type ChatMessageDto } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { useSelection } from '@/shared/state/selection';
import { ErrorText } from '@/shared/ui/ErrorText';
import { personalFeedFilter } from './personalFeed';
import { RollStatistics } from './RollStatistics';
import { parseChatInput } from './chatInput';
import { ChatLine } from './ChatLine';
import { ChatFeedTabs, type ChatFeed } from './ChatFeedTabs';
import { ChatComposer } from './ChatComposer';
import { RequestRollsDialog } from './RequestRollsDialog';
import './personalFeed.css';

export { parseChatInput, type ChatInput } from './chatInput';
const PAGE = 50;

/** Chat with dice rolls (bottom panel). */
export function ChatPanel() {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();
  const characterId = useSelection((s) => s.characterId);
  const [input, setInput] = useState('');
  const [feed, setFeed] = useState<ChatFeed>('all');
  const [older, setOlder] = useState<ChatMessageDto[]>([]);
  const [noMore, setNoMore] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [requestingRolls, setRequestingRolls] = useState(false);
  const bottom = useRef<HTMLDivElement>(null);

  const recent = useSnapshotSelect((s) => s.chat) ?? [];
  const characters = useSnapshotSelect((s) => s.characters);
  const users = useSnapshotSelect((s) => s.users);
  const userName = useSnapshotSelect((s) => s.users.find((u) => u.id === campaign?.user_id)?.name);
  const mine = useMemo(
    () => personalFeedFilter(campaign?.user_id, userName, characters ?? []),
    [campaign?.user_id, userName, characters],
  );
  const messages = [...new Map([...older, ...recent].map((m) => [m.id, m])).values()];
  const visibleMessages = feed === 'mine' ? messages.filter(mine) : messages;
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const character = useSnapshotSelect((s) => s.characters.find((c) => c.id === characterId));
  // Field references (@str_mod) read the selected character's sheet if the user may use it.
  const rollAs =
    character && (isGm || character.owner === campaign?.user_id) ? character : undefined;

  useEffect(() => {
    bottom.current?.scrollIntoView({ block: 'end' });
  }, [recent.length, feed]);

  const history = useMutation({
    mutationFn: () => unwrap(commands.chatHistory(messages[0]?.id ?? null, PAGE)),
    onSuccess: (page) => {
      if (page.length < PAGE) setNoMore(true);
      setOlder((prev) => [...page, ...prev]);
    },
  });

  const send = (e: SyntheticEvent) => {
    e.preventDefault();
    setLocalError(null);
    const parsed = parseChatInput(input);
    if (parsed.kind === 'empty') return;
    if (parsed.kind === 'roll' && parsed.hidden && !isGm) {
      setLocalError(t('chat.hiddenGmOnly'));
      return;
    }
    submit.mutate(
      {
        intent:
          parsed.kind === 'text'
            ? { kind: 'send_message', id: uuidv7(), body: parsed.body }
            : {
                kind: 'roll_dice',
                id: uuidv7(),
                expression: parsed.expression,
                hidden: parsed.hidden,
                character_id: rollAs?.id ?? null,
                roll: null,
              },
      },
      {
        onSuccess: () => {
          setInput('');
        },
      },
    );
  };

  return (
    <section className="chat-panel" aria-label={t('panels.chat')}>
      <ChatFeedTabs feed={feed} setFeed={setFeed} t={t} />
      {isGm && (
        <div className="chat-gm-actions">
          <button
            type="button"
            onClick={() => {
              setRequestingRolls(true);
            }}
          >
            {t('chat.request.title')}
          </button>
        </div>
      )}
      {isGm && requestingRolls && (
        <RequestRollsDialog
          characters={characters ?? []}
          users={users ?? []}
          onClose={() => {
            setRequestingRolls(false);
          }}
        />
      )}
      {feed === 'statistics' ? (
        <RollStatistics />
      ) : (
        <>
          <ol className="chat-list">
            {!noMore && (
              <li className="chat-more">
                <button
                  type="button"
                  disabled={history.isPending}
                  onClick={() => {
                    history.mutate();
                  }}
                >
                  {t('chat.loadOlder')}
                </button>
              </li>
            )}
            {feed === 'mine' && visibleMessages.length === 0 && (
              <li className="chat-feed-empty">
                {t('chat.mineEmpty')}
                {!noMore && <small>{t('chat.mineHistoryHint')}</small>}
              </li>
            )}
            {visibleMessages.map((m) => (
              <ChatLine key={m.id} message={m} />
            ))}
            <div ref={bottom} />
          </ol>
          <ChatComposer
            input={input}
            setInput={setInput}
            send={send}
            rollAs={rollAs}
            submit={submit}
            t={t}
          />
          {localError && (
            <p role="alert" className="error-text">
              {localError}
            </p>
          )}
          <ErrorText error={submit.error ?? history.error} />
        </>
      )}
    </section>
  );
}

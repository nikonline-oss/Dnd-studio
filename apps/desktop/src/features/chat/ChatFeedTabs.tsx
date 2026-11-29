import type { Dispatch, SetStateAction } from 'react';
import type { TFunction } from 'i18next';

export type ChatFeed = 'all' | 'mine' | 'statistics';
interface Props {
  feed: ChatFeed;
  setFeed: Dispatch<SetStateAction<ChatFeed>>;
  t: TFunction;
}
export function ChatFeedTabs({ feed, setFeed, t }: Props) {
  return (
    <div className="chat-feed-tabs" role="group" aria-label={t('chat.feedFilter')}>
      <button
        type="button"
        aria-pressed={feed === 'all'}
        onClick={() => {
          setFeed('all');
        }}
      >
        {t('chat.allFeed')}
      </button>
      <button
        type="button"
        aria-pressed={feed === 'mine'}
        title={t('chat.mineHint')}
        onClick={() => {
          setFeed('mine');
        }}
      >
        {t('chat.myFeed')}
      </button>
      <button
        type="button"
        aria-pressed={feed === 'statistics'}
        onClick={() => {
          setFeed('statistics');
        }}
      >
        {t('chat.statistics.title')}
      </button>
    </div>
  );
}

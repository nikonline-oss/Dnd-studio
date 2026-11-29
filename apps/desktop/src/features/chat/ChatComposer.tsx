import type { Dispatch, SetStateAction, SyntheticEvent } from 'react';
import type { TFunction } from 'i18next';
import type { CharacterDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { Icon } from '@/shared/ui/Icon';

interface Props {
  input: string;
  setInput: Dispatch<SetStateAction<string>>;
  send: (e: SyntheticEvent) => void;
  rollAs: Pick<CharacterDto, 'name'> | undefined;
  submit: Pick<ReturnType<typeof useSubmitIntent>, 'isPending'>;
  t: TFunction;
}
export function ChatComposer({ input, setInput, send, rollAs, submit, t }: Props) {
  return (
    <form className="chat-input" onSubmit={send}>
      <Icon name="dice" className="chat-input-icon" />
      <input
        aria-label={t('chat.input')}
        placeholder={t('chat.placeholder')}
        value={input}
        maxLength={4000}
        onChange={(e) => {
          setInput(e.target.value);
        }}
      />
      {rollAs && <span className="chat-as">{t('chat.rollingAs', { name: rollAs.name })}</span>}
      <button
        type="submit"
        className="icon-button btn-primary"
        aria-label={t('chat.send')}
        title={t('chat.send')}
        disabled={submit.isPending}
      >
        <Icon name="send" />
      </button>
    </form>
  );
}

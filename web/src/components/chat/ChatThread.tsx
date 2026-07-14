import type { ChatMessageView } from "../../api/types";
import { ChatMessage } from "./ChatMessage";

interface ChatThreadProps {
  messages: ChatMessageView[];
  caseId: string;
  loading?: boolean;
}

export function ChatThread({ messages, caseId, loading }: ChatThreadProps) {
  return (
    <div className="flex flex-1 flex-col gap-4 overflow-y-auto px-1 py-2">
      {messages.length === 0 && !loading && (
        <p className="py-12 text-center text-sm text-slate-500">
          Faça uma pergunta sobre as evidências deste case.
        </p>
      )}
      {messages.map((message) => (
        <ChatMessage key={message.id} message={message} caseId={caseId} />
      ))}
      {loading && (
        <div className="flex justify-start">
          <div className="max-w-[85%] rounded-2xl border border-slate-800 bg-slate-900/80 px-4 py-3 text-sm text-slate-400">
            Pensando...
          </div>
        </div>
      )}
    </div>
  );
}

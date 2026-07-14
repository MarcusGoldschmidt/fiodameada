import { useState } from "react";
import type { ChatMessageView } from "../../api/types";
import { CitationList } from "./CitationList";
import { ToolingPanel } from "./ToolingPanel";

interface ChatMessageProps {
  message: ChatMessageView;
  caseId: string;
}

export function ChatMessage({ message, caseId }: ChatMessageProps) {
  const [toolingOpen, setToolingOpen] = useState(false);
  const isUser = message.role === "user";
  const tooling = message.metadata?.tooling;
  const citations = message.metadata?.citations ?? [];

  return (
    <div className={`flex ${isUser ? "justify-end" : "justify-start"}`}>
      <div
        className={`max-w-[85%] rounded-2xl border px-4 py-3 ${
          isUser
            ? "border-cyan-500/30 bg-cyan-500/10 text-slate-100"
            : "border-slate-800 bg-slate-900/80 text-slate-200"
        }`}
      >
        <div className="flex items-start justify-between gap-3">
          <p className="whitespace-pre-wrap text-sm leading-relaxed">{message.content}</p>
          {!isUser && tooling && (
            <button
              type="button"
              onClick={() => setToolingOpen((open) => !open)}
              className="shrink-0 rounded-md border border-slate-700 p-1.5 text-slate-400 transition hover:border-cyan-500/40 hover:text-cyan-300"
              title="Ver tooling interno"
              aria-label="Ver tooling interno"
              aria-expanded={toolingOpen}
            >
              <svg
                xmlns="http://www.w3.org/2000/svg"
                viewBox="0 0 20 20"
                fill="currentColor"
                className="h-4 w-4"
              >
                <path
                  fillRule="evenodd"
                  d="M11.983 1.907a.75.75 0 0 0-1.292-.657l-8.5 9.5A.75.75 0 0 0 2.75 12h6.382l-1.292 1.293a.75.75 0 1 0 1.061 1.061l2.5-2.5a.75.75 0 0 0 0-1.061l-2.5-2.5a.75.75 0 0 0-1.06 0Zm-2.39 4.247a.75.75 0 0 0-1.233.832l4.5 6.75a.75.75 0 0 0 1.233-.832l-4.5-6.75Z"
                  clipRule="evenodd"
                />
              </svg>
            </button>
          )}
        </div>

        {!isUser && citations.length > 0 && (
          <CitationList citations={citations} />
        )}

        {!isUser && tooling && toolingOpen && (
          <ToolingPanel tooling={tooling} caseId={caseId} />
        )}
      </div>
    </div>
  );
}

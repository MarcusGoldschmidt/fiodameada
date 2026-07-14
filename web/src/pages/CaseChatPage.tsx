import { useEffect, useRef, useState } from "react";
import { useParams } from "react-router-dom";
import { api, ApiError } from "../api/client";
import type { CaseView, ChatMessageView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { ChatInput } from "../components/chat/ChatInput";
import { ChatThread } from "../components/chat/ChatThread";

export function CaseChatPage() {
  const { caseId } = useParams();
  const [caseData, setCaseData] = useState<CaseView | null>(null);
  const [messages, setMessages] = useState<ChatMessageView[]>([]);
  const [input, setInput] = useState("");
  const [loading, setLoading] = useState(true);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const threadEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!caseId) return;
    const id = caseId;

    let cancelled = false;

    async function load() {
      setLoading(true);
      setError(null);
      try {
        const [caseView, chatMessages] = await Promise.all([
          api.getCase(id),
          api.listChatMessages(id),
        ]);
        if (!cancelled) {
          setCaseData(caseView);
          setMessages(chatMessages);
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof ApiError ? err.message : "Falha ao carregar chat");
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    void load();
    return () => {
      cancelled = true;
    };
  }, [caseId]);

  useEffect(() => {
    threadEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, sending]);

  async function handleSend() {
    if (!caseId || !input.trim() || sending) return;

    const query = input.trim();
    setInput("");
    setSending(true);
    setError(null);

    try {
      const response = await api.sendChatMessage(caseId, {
        query,
        mode: "hybrid_graph",
      });
      setMessages((prev) => [
        ...prev,
        response.user_message,
        response.assistant_message,
      ]);
    } catch (err) {
      setInput(query);
      setError(err instanceof ApiError ? err.message : "Falha ao enviar mensagem");
    } finally {
      setSending(false);
    }
  }

  async function handleClear() {
    if (!caseId || sending) return;
    if (!window.confirm("Limpar todo o histórico deste chat?")) return;

    setError(null);
    try {
      await api.clearChatMessages(caseId);
      setMessages([]);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Falha ao limpar chat");
    }
  }

  if (!caseId) {
    return <p className="text-slate-400">Case não informado.</p>;
  }

  return (
    <div className="flex h-[calc(100vh-8rem)] flex-col">
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          { label: caseData?.name ?? caseId, to: `/cases/${caseId}/status` },
          { label: "Chat" },
        ]}
      />

      <div className="mb-4 flex items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold text-slate-100">Chat</h1>
          <p className="mt-1 text-sm text-slate-500">
            Perguntas com RAG + GraphRAG sobre as evidências do case.
          </p>
        </div>
        {messages.length > 0 && (
          <button
            type="button"
            onClick={() => void handleClear()}
            disabled={sending}
            className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-400 transition hover:border-red-500/40 hover:text-red-300 disabled:opacity-40"
          >
            Limpar
          </button>
        )}
      </div>

      {error && (
        <div className="mb-4 rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      <div className="flex min-h-0 flex-1 flex-col rounded-xl border border-slate-800 bg-slate-950/40">
        {loading ? (
          <p className="p-6 text-sm text-slate-500">Carregando histórico...</p>
        ) : (
          <ChatThread messages={messages} caseId={caseId} loading={sending} />
        )}
        <div className="border-t border-slate-800 p-4">
          <ChatInput
            value={input}
            onChange={setInput}
            onSubmit={() => void handleSend()}
            disabled={loading || sending}
          />
        </div>
      </div>
      <div ref={threadEndRef} />
    </div>
  );
}

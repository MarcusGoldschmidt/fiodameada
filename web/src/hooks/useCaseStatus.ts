import { useEffect, useState } from "react";
import { api } from "../api/client";
import type { CaseStatusView } from "../api/types";

export function useCaseStatus(caseId: string | undefined, intervalMs = 1500) {
  const [status, setStatus] = useState<CaseStatusView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!caseId) return;

    let cancelled = false;

    async function load() {
      try {
        const data = await api.getCaseStatus(caseId!);
        if (!cancelled) {
          setStatus(data);
          setError(null);
          setLoading(false);
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "failed to load status");
          setLoading(false);
        }
      }
    }

    load();
    const timer = window.setInterval(() => {
      if (!document.hidden) load();
    }, intervalMs);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [caseId, intervalMs]);

  return { status, error, loading };
}

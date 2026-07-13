import { useEffect, useState } from "react";
import { api } from "../api/client";
import type { JobView } from "../api/types";

export function useActiveJobs(caseId: string | undefined, intervalMs = 1500) {
  const [jobs, setJobs] = useState<JobView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!caseId) return;

    let cancelled = false;

    async function load() {
      try {
        const [running, retrying] = await Promise.all([
          api.listJobs(caseId!, { status: "Running" }),
          api.listJobs(caseId!, { status: "Retrying" }),
        ]);
        if (!cancelled) {
          setJobs([...running, ...retrying]);
          setError(null);
          setLoading(false);
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "failed to load jobs");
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

  return { jobs, error, loading };
}

import { useEffect, useState } from "react";
import { Navigate, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { PipelineStatusPanel } from "../components/PipelineStatusPanel";
import { useActiveJobs } from "../hooks/useActiveJobs";
import { useCaseStatus } from "../hooks/useCaseStatus";

export function CaseStatusPage() {
  const { caseId } = useParams();
  const { status, error, loading } = useCaseStatus(caseId);
  const {
    jobs: activeJobs,
    error: jobsError,
    loading: jobsLoading,
  } = useActiveJobs(caseId);
  const [caseView, setCaseView] = useState<CaseView | null>(null);

  useEffect(() => {
    if (!caseId) return;
    api
      .getCase(caseId)
      .then(setCaseView)
      .catch(() => setCaseView(null));
  }, [caseId]);

  if (!caseId) return <Navigate to="/" replace />;
  if (loading && !status) {
    return <p className="text-slate-400">Loading status…</p>;
  }
  if (error) return <p className="text-red-400">{error}</p>;
  if (!status) return null;

  return (
    <>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          { label: caseView?.name ?? "…", to: `/cases/${encodeURIComponent(caseId)}` },
        ]}
        loading={!caseView}
      />
      {jobsError && !jobsLoading && (
        <p className="mb-4 text-sm text-amber-400">
          Active jobs unavailable: {jobsError}
        </p>
      )}
      <PipelineStatusPanel status={status} activeJobs={activeJobs} caseId={caseId} />
    </>
  );
}

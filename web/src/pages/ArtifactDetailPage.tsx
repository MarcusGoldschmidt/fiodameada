import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { ArtifactView, CaseView, EvidenceView, SourceView } from "../api/types";
import { Breadcrumbs, type BreadcrumbItem } from "../components/Breadcrumbs";
import { ArtifactContentActions } from "../components/ContentActions";
import { JsonBlock } from "../components/JsonBlock";
import { artifactLabel, evidenceLabel } from "../utils/breadcrumb";

export function ArtifactDetailPage() {
  const { artifactId } = useParams();
  const [artifact, setArtifact] = useState<ArtifactView | null>(null);
  const [evidence, setEvidence] = useState<EvidenceView | null>(null);
  const [source, setSource] = useState<SourceView | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!artifactId) return;
    api
      .getArtifact(artifactId)
      .then(async (artifactData) => {
        setArtifact(artifactData);
        const evidenceData = await api.getEvidence(artifactData.evidence_id);
        setEvidence(evidenceData);
        const [sourceData, caseData] = await Promise.all([
          api.getSource(evidenceData.source_id),
          api.getCase(evidenceData.case_id),
        ]);
        setSource(sourceData);
        setCaseView(caseData);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [artifactId]);

  if (!artifactId) return null;
  if (loading) return <p className="text-slate-400">Loading artifact…</p>;
  if (error) return <p className="text-red-400">{error}</p>;
  if (!artifact) return null;

  const breadcrumbItems: BreadcrumbItem[] = [
    { label: "Cases", to: "/" },
  ];

  if (caseView) {
    breadcrumbItems.push({
      label: caseView.name,
      to: `/cases/${encodeURIComponent(caseView.id)}/status`,
    });
  }

  if (source) {
    breadcrumbItems.push({
      label: source.name,
      to: `/sources/${encodeURIComponent(source.id)}/evidences`,
    });
  }

  if (evidence) {
    breadcrumbItems.push({
      label: evidenceLabel(evidence.source_key),
      title: evidence.source_key,
      to: `/evidences/${encodeURIComponent(evidence.id)}`,
    });
  }

  breadcrumbItems.push({
    label: artifactLabel(artifact.artifact_group, artifact.artifact_key),
    title: `${artifact.artifact_group}:${artifact.artifact_key}`,
  });

  const evidenceLink = `/evidences/${encodeURIComponent(artifact.evidence_id)}`;

  return (
    <div className="space-y-4">
      <Breadcrumbs items={breadcrumbItems} />

      <h1 className="text-2xl font-semibold font-mono">
        {artifact.artifact_group}:{artifact.artifact_key}
      </h1>
      <div className="text-sm text-slate-400">
        evidence{" "}
        <Link
          to={evidenceLink}
          className="font-mono text-cyan-300 hover:underline"
        >
          {artifact.evidence_id}
        </Link>
      </div>

      <ArtifactContentActions
        artifactGroup={artifact.artifact_group}
        artifactKey={artifact.artifact_key}
        value={artifact.value}
      />

      <JsonBlock value={artifact.value} />
    </div>
  );
}

import { Navigate, Route, Routes, useParams } from "react-router-dom";
import { Layout } from "./components/Layout";
import { ArtifactDetailPage } from "./pages/ArtifactDetailPage";
import { CaseStatusPage } from "./pages/CaseStatusPage";
import { CasesPage } from "./pages/CasesPage";
import { EvidenceDetailPage } from "./pages/EvidenceDetailPage";
import { EvidencesPage } from "./pages/EvidencesPage";
import { SourcesPage } from "./pages/SourcesPage";
import { SearchPage } from "./pages/SearchPage";
import { GraphPage } from "./pages/GraphPage";
import { CaseChatPage } from "./pages/CaseChatPage";
import { JobDetailPage } from "./pages/JobDetailPage";
import { JobsPage } from "./pages/JobsPage";

export function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<CasesPage />} />
        <Route path="cases/:caseId/status" element={<CaseStatusPage />} />
        <Route path="cases/:caseId/jobs" element={<JobsPage />} />
        <Route path="cases/:caseId/sources" element={<SourcesPage />} />
        <Route path="cases/:caseId/search" element={<SearchPage />} />
        <Route path="cases/:caseId/graph" element={<GraphPage />} />
        <Route path="cases/:caseId/chat" element={<CaseChatPage />} />
        <Route path="sources/:sourceId/evidences" element={<EvidencesPage />} />
        <Route path="evidences/:evidenceId" element={<EvidenceDetailPage />} />
        <Route path="jobs/:jobId" element={<JobDetailPage />} />
        <Route path="artifacts/:artifactId" element={<ArtifactDetailPage />} />
        <Route path="cases/:caseId" element={<CaseRedirect />} />
      </Route>
    </Routes>
  );
}

function CaseRedirect() {
  const { caseId } = useParams();
  return <Navigate to={`/cases/${caseId}/status`} replace />;
}

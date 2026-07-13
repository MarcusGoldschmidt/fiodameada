import { Navigate, Route, Routes, useParams } from "react-router-dom";
import { Layout } from "./components/Layout";
import { ArtifactDetailPage } from "./pages/ArtifactDetailPage";
import { CaseStatusPage } from "./pages/CaseStatusPage";
import { CasesPage } from "./pages/CasesPage";
import { EvidenceDetailPage } from "./pages/EvidenceDetailPage";
import { EvidencesPage } from "./pages/EvidencesPage";
import { SourcesPage } from "./pages/SourcesPage";
import { SearchPage } from "./pages/SearchPage";

export function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<CasesPage />} />
        <Route path="cases/:caseId/status" element={<CaseStatusPage />} />
        <Route path="cases/:caseId/sources" element={<SourcesPage />} />
        <Route path="cases/:caseId/search" element={<SearchPage />} />
        <Route path="sources/:sourceId/evidences" element={<EvidencesPage />} />
        <Route path="evidences/:evidenceId" element={<EvidenceDetailPage />} />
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

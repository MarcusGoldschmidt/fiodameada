import { Link, Outlet, useParams } from "react-router-dom";

export function Layout() {
  const { caseId } = useParams();

  return (
    <div className="min-h-screen">
      <header className="border-b border-slate-800 bg-slate-900/80 backdrop-blur">
        <div className="mx-auto flex w-[99%] items-center justify-between px-4 py-4">
          <Link to="/" className="text-lg font-semibold tracking-tight text-cyan-300">
            Fio da Meada
          </Link>
          {caseId && (
            <nav className="flex gap-4 text-sm text-slate-400">
              <Link
                to={`/cases/${caseId}`}
                className="hover:text-cyan-300"
              >
                Case
              </Link>
              <Link
                to={`/cases/${caseId}/status`}
                className="hover:text-cyan-300"
              >
                Pipeline
              </Link>
              <Link
                to={`/cases/${caseId}/jobs`}
                className="hover:text-cyan-300"
              >
                Jobs
              </Link>
              <Link
                to={`/cases/${caseId}/sources`}
                className="hover:text-cyan-300"
              >
                Sources
              </Link>
              <Link
                to={`/cases/${caseId}/search`}
                className="hover:text-cyan-300"
              >
                Busca
              </Link>
              <Link
                to={`/cases/${caseId}/graph`}
                className="hover:text-cyan-300"
              >
                Grafo
              </Link>
              <Link
                to={`/cases/${caseId}/chat`}
                className="hover:text-cyan-300"
              >
                Chat
              </Link>
            </nav>
          )}
        </div>
      </header>
      <main className="mx-auto w-[99%] px-4 py-6">
        <Outlet />
      </main>
    </div>
  );
}

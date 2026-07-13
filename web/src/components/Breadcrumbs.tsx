import { Link } from "react-router-dom";

export interface BreadcrumbItem {
  label: string;
  to?: string;
  title?: string;
}

interface BreadcrumbsProps {
  items: BreadcrumbItem[];
  loading?: boolean;
}

export function Breadcrumbs({ items, loading = false }: BreadcrumbsProps) {
  if (items.length === 0) return null;

  return (
    <nav aria-label="Breadcrumb" className="mb-4 text-sm">
      <ol className="flex flex-wrap items-center gap-1 text-slate-400">
        {items.map((item, index) => {
          const isLast = index === items.length - 1;
          const label = loading && isLast ? "…" : item.label;
          const title = item.title ?? (item.label !== label ? item.label : undefined);

          return (
            <li key={index} className="flex min-w-0 items-center gap-1">
              {index > 0 && <span className="text-slate-600" aria-hidden="true">/</span>}
              {item.to && !isLast ? (
                <Link
                  to={item.to}
                  title={title}
                  className="truncate hover:text-cyan-300"
                >
                  {label}
                </Link>
              ) : (
                <span
                  title={title}
                  className={`truncate ${isLast ? "text-slate-200" : ""}`}
                  aria-current={isLast ? "page" : undefined}
                >
                  {label}
                </span>
              )}
            </li>
          );
        })}
      </ol>
    </nav>
  );
}

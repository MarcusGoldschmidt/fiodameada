import type { ItemSpec } from "./item.js";
import type { Pagination, PaginationKind } from "./pagination.js";

export interface Loader {
  kind(): string;
  load(session: LoaderSession, pagination: Pagination): Promise<void>;
}

export interface LoaderSession {
  params(): Promise<unknown>;
  currentPagination(): Promise<Pagination>;
  addPage(pagination: Pagination): Promise<void>;
  addChildPage(key: string, kind: PaginationKind): Promise<void>;
  addItem(spec: ItemSpec, data: Uint8Array | string): Promise<void>;
}

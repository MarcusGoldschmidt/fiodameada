import type { ItemSpec } from "./item.js";
import type { Pagination, PaginationKind } from "./pagination.js";

export type SessionEventLevel = "trace" | "debug" | "info" | "warn" | "error";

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
  event(
    level: SessionEventLevel,
    message: string,
    properties?: Record<string, unknown>,
  ): Promise<void>;
  trace(message: string, properties?: Record<string, unknown>): Promise<void>;
  debug(message: string, properties?: Record<string, unknown>): Promise<void>;
  info(message: string, properties?: Record<string, unknown>): Promise<void>;
  warn(message: string, properties?: Record<string, unknown>): Promise<void>;
  error(message: string, properties?: Record<string, unknown>): Promise<void>;
}

export type PaginationKind =
  | { type: "None" }
  | { type: "Page"; page: number; per_page: number }
  | { type: "Cursor"; cursor: string }
  | { type: "Struct"; value: unknown }
  | { type: "IntCursor"; cursor: number }
  | { type: "FloatCursor"; cursor: number }
  | { type: "CursorJson"; json: string };

export interface Pagination {
  key: string;
  parent_id?: string | null;
  kind: PaginationKind;
}

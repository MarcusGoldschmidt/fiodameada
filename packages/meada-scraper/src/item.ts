/** Item group label (e.g. "PAGES", "FILES"). */
export type ItemGroupName = string;

export interface ItemSpec {
  id: string;
  item_group: ItemGroupName;
  source_key: string;
  content_type?: string | null;
  properties?: Record<string, unknown>;
}

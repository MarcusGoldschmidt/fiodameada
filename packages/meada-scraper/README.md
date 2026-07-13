# meada-scraper

TypeScript types for loaders and scrapers running in `meada-runtime`.

## Install (local workspace)

```json
{
  "dependencies": {
    "meada-scraper": "file:../../packages/meada-scraper"
  }
}
```

## Usage

```typescript
import type { Loader, LoaderSession, Pagination } from "meada-scraper";

export default {
  kind: () => "web",
  async load(session: LoaderSession, pagination: Pagination) {
    const doc = await meada.scraper.get("https://example.com");
    await session.addItem(
      {
        id: doc.url,
        item_group: "PAGES",
        source_key: doc.url,
        content_type: "text/html",
      },
      doc.text(),
    );
  },
} satisfies Loader;
```

Runtime APIs are available on `globalThis.meada` (`scraper`, `loader`).

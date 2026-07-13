import type { LoaderSession } from "./loader.js";
import type { Scraper } from "./scraper.js";

export interface MeadaGlobal {
  log(message: string): void;
  ping(): string;
  scraper: Scraper;
  loader: LoaderSession;
}

declare global {
  const meada: MeadaGlobal;
}

export {};

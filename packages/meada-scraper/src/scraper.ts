export type HttpMethod = "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD";

export interface RequestOptions {
  method?: HttpMethod;
  headers?: Record<string, string>;
  timeoutMs?: number;
  body?: string;
  json?: unknown;
}

export interface Element {
  tag(): string;
  text(): string;
  html(): string;
  attr(name: string): string | null;
  select(selector: string): Element[];
  selectOne(selector: string): Element | null;
}

export interface HttpResponse {
  readonly url: string;
  readonly status: number;
  readonly contentType: string | null;
  bytes(): Uint8Array;
  text(): string;
  json(): unknown;
  select(selector: string): Element[];
  selectOne(selector: string): Element | null;
}

export interface Scraper {
  request(url: string, options?: RequestOptions): Promise<HttpResponse>;
  get(
    url: string,
    options?: Omit<RequestOptions, "method" | "body" | "json">,
  ): Promise<HttpResponse>;
  post(url: string, options?: Omit<RequestOptions, "method">): Promise<HttpResponse>;
  put(url: string, options?: Omit<RequestOptions, "method">): Promise<HttpResponse>;
  patch(url: string, options?: Omit<RequestOptions, "method">): Promise<HttpResponse>;
  delete(
    url: string,
    options?: Omit<RequestOptions, "method" | "body" | "json">,
  ): Promise<HttpResponse>;
}

function createElement(raw, ops) {
  return {
    tag: () => raw.tag,
    text: () => raw.text,
    html: () => raw.html,
    attr: (name) => raw.attributes[name] ?? null,
    select: (selector) =>
      ops.op_scraper_element_select(raw.html, selector).map((el) => createElement(el, ops)),
    selectOne: (selector) => {
      const found = ops.op_scraper_element_select_one(raw.html, selector);
      return found ? createElement(found, ops) : null;
    },
  };
}

function createResponse(ops, meta) {
  const handle = meta.handle;
  return {
    url: meta.url,
    status: meta.status,
    contentType: meta.content_type ?? null,
    bytes: () => new Uint8Array(ops.op_scraper_bytes(handle)),
    text: () => ops.op_scraper_text(handle),
    json: () => ops.op_scraper_json(handle),
    select: (selector) =>
      ops.op_scraper_select(handle, selector).map((el) => createElement(el, ops)),
    selectOne: (selector) => {
      const raw = ops.op_scraper_select_one(handle, selector);
      return raw ? createElement(raw, ops) : null;
    },
  };
}

function normalizeOptions(options) {
  if (!options) {
    return null;
  }

  const normalized = { ...options };
  if (normalized.timeoutMs !== undefined) {
    normalized.timeout_ms = normalized.timeoutMs;
    delete normalized.timeoutMs;
  }
  return normalized;
}

export function createScraper(ops) {
  const request = async (url, options = undefined) => {
    const meta = await ops.op_scraper_request(url, normalizeOptions(options));
    return createResponse(ops, meta);
  };

  return {
    request,
    get: (url, options = undefined) => request(url, { ...options, method: "GET" }),
    post: (url, options = undefined) => request(url, { ...options, method: "POST" }),
    put: (url, options = undefined) => request(url, { ...options, method: "PUT" }),
    patch: (url, options = undefined) => request(url, { ...options, method: "PATCH" }),
    delete: (url, options = undefined) => request(url, { ...options, method: "DELETE" }),
  };
}

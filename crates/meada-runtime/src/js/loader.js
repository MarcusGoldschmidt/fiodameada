function toBytes(data) {
  if (typeof data === "string") {
    const bytes = new Uint8Array(data.length);
    for (let i = 0; i < data.length; i++) {
      bytes[i] = data.charCodeAt(i);
    }
    return bytes;
  }
  return data;
}

export function createLoaderApi(ops) {
  return {
    params: () => ops.op_loader_params(),
    currentPagination: () => ops.op_loader_current_pagination(),
    addPage: (pagination) => ops.op_loader_add_page(pagination),
    addChildPage: (key, kind) => ops.op_loader_add_child_page(key, kind),
    addItem: (spec, data) => ops.op_loader_add_item(spec, toBytes(data)),
    event: (level, message, properties) =>
      ops.op_loader_event(level, message, properties ?? null),
    trace: (message, properties) => ops.op_loader_event("trace", message, properties ?? null),
    debug: (message, properties) => ops.op_loader_event("debug", message, properties ?? null),
    info: (message, properties) => ops.op_loader_event("info", message, properties ?? null),
    warn: (message, properties) => ops.op_loader_event("warn", message, properties ?? null),
    error: (message, properties) => ops.op_loader_event("error", message, properties ?? null),
  };
}

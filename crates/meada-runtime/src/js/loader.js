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
  };
}

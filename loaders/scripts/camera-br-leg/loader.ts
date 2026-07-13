import type { Loader, LoaderSession, Pagination } from "@meada/scraper";

import {
  chamberToPlpType,
  downloadPlpFile,
  extractPlp,
  getFullName,
  type CameraBrLegParams,
  type PLPFileData,
} from "./cameraleg-plp.ts";

const ROOT_PAGINATION_KEY = "$$MEADA_ROOT_PAGINATION";

function cursorValue(pagination: Pagination): string {
  if (pagination.kind.type === "Cursor") {
    return pagination.kind.cursor;
  }
  return "";
}

function parsePlpFile(pagination: Pagination): PLPFileData {
  if (pagination.kind.type !== "CursorJson") {
    throw new Error("PLPFile pagination must use CursorJson");
  }
  return JSON.parse(pagination.kind.json) as PLPFileData;
}

export default {
  kind: () => "camera-br-leg",
  async load(session: LoaderSession, pagination: Pagination) {
    if (pagination.key === ROOT_PAGINATION_KEY) {
      const params = (await session.params()) as CameraBrLegParams;
      for (const id of params.plp_ids) {
        await session.addChildPage("PLP", { type: "Cursor", cursor: id });
      }
      return;
    }

    if (pagination.key === "PLP") {
      const plpId = cursorValue(pagination);
      if (!plpId) {
        throw new Error("no PLP id found");
      }

      const params = (await session.params()) as CameraBrLegParams;
      const plp = await extractPlp(plpId, chamberToPlpType(params.chamber));

      await session.addItem(
        {
          id: plpId,
          item_group: "PLP",
          source_key: plpId,
          properties: {
            plpId,
            filesCount: plp.files.length,
          },
        },
        "",
      );

      for (const file of plp.files) {
        await session.addPage({
          key: "PLPFile",
          parent_id: plpId,
          kind: {
            type: "CursorJson",
            json: JSON.stringify(file),
          },
        });
      }
      return;
    }

    if (pagination.key === "PLPFile") {
      const file = parsePlpFile(pagination);
      const download = await downloadPlpFile(file);

      await session.addItem(
        {
          id: getFullName(file),
          item_group: "FILES",
          source_key: file.link,
          content_type: "application/pdf",
          properties: {
            id: file.id,
            type: file.type,
            data: file.data,
            ementa: file.ementa,
            dataApresentacao: file.dataApresentacao,
            autor: file.autor,
            link: file.link,
            parent_id: file.id,
          },
        },
        download,
      );
    }
  },
} satisfies Loader;

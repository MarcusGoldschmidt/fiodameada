import type { Element } from "@meada/scraper";

export type PlpType = "CAMARA" | "SENADO";

export interface PLPFileData {
  id: string;
  type: string;
  data: Record<string, string>;
  ementa: string;
  dataApresentacao: string;
  autor: string;
  link: string;
}

export interface PLP {
  id: string;
  files: PLPFileData[];
}

export interface CameraBrLegParams {
  chamber: "camara" | "senado";
  plp_ids: string[];
}

export function chamberToPlpType(chamber: CameraBrLegParams["chamber"]): PlpType {
  return chamber === "senado" ? "SENADO" : "CAMARA";
}

export function setData(file: PLPFileData, key: string, value: string): void {
  file.data[key] = value;
}

export function setLinkCamara(file: PLPFileData, href: string): void {
  file.link = `https://www.camara.leg.br/proposicoesWeb/${href}`;
}

export function getFullName(file: PLPFileData): string {
  const ementa = file.ementa.replaceAll("/", "-");
  const data = file.dataApresentacao.replaceAll("/", "-");
  return `${file.id}/${ementa}-${data}`;
}

export function newFileData(proposicaoId: string, plpType: string): PLPFileData {
  return {
    id: proposicaoId,
    type: plpType,
    data: {},
    ementa: "",
    dataApresentacao: "",
    autor: "",
    link: "",
  };
}

function childText(element: { selectOne(selector: string): { text(): string } | null }, selector: string): string {
  return element.selectOne(selector)?.text() ?? "";
}

function childAttr(
  element: { selectOne(selector: string): { attr(name: string): string | null } | null },
  selector: string,
  name: string,
): string {
  return element.selectOne(selector)?.attr(name) ?? "";
}

async function extractPlpCamaraFileData(
  proposicaoId: string,
  plpType: string,
  url: string,
  extract: (data: PLPFileData, row: Element | null) => void,
): Promise<PLPFileData[]> {
  const doc = await meada.scraper.get(url, { timeoutMs: 20_000 });
  const rows = doc.select(".coresAlternadas tr");
  const files: PLPFileData[] = [];

  for (const row of rows) {
    const file = newFileData(proposicaoId, plpType);
    extract(file, row);
    files.push(file);
  }

  return files;
}

async function extractPlpSenadoFileData(
  proposicaoId: string,
  plpType: string,
  url: string,
  extract: (data: PLPFileData, row: Element | null) => void,
): Promise<PLPFileData[]> {
  const doc = await meada.scraper.get(url, { timeoutMs: 20_000 });
  const container = doc.selectOne("#materia_documentos_emendas");
  if (!container) {
    return [];
  }

  const rows = container.select(".div-zebra > .sf-texto-materia");
  const files: PLPFileData[] = [];

  for (const row of rows) {
    const file = newFileData(proposicaoId, plpType);
    extract(file, row);
    files.push(file);
  }

  return files;
}

export async function extractCamaraPlp(proposicaoId: string): Promise<PLP> {
  const plp: PLP = { id: proposicaoId, files: [] };

  plp.files.push(
    ...(await extractPlpCamaraFileData(
      proposicaoId,
      "Destaques",
      `https://www.camara.leg.br/proposicoesWeb/prop_destaques?idProposicao=${proposicaoId}&subst=0`,
      (data, row) => {
        if (!row) return;
        setData(data, "ementa", childText(row, "td:nth-child(1)"));
        setData(data, "dataApresentacao", childText(row, "td:nth-child(2)"));
        setData(data, "autor", childText(row, "td:nth-child(3)"));
        setLinkCamara(data, childAttr(row, "td:nth-child(4) a", "href"));
      },
    )),
  );

  plp.files.push(
    ...(await extractPlpCamaraFileData(
      proposicaoId,
      "EmentaProjeto",
      `https://www.camara.leg.br/proposicoesWeb/prop_emendas?idProposicao=${proposicaoId}&subst=0`,
      (data, row) => {
        if (!row) return;
        data.ementa = childText(row, "td:nth-child(1)");
        data.dataApresentacao = childText(row, "td:nth-child(3)");
        data.autor = childText(row, "td:nth-child(4)");
        setLinkCamara(data, childAttr(row, "td:nth-child(5) a", "href"));
      },
    )),
  );

  plp.files.push(
    ...(await extractPlpCamaraFileData(
      proposicaoId,
      "HistoricoDePareceres",
      `https://www.camara.leg.br/proposicoesWeb/prop_pareceres_substitutivos_votos?idProposicao=${proposicaoId}&subst=0`,
      (data, row) => {
        if (!row) return;
        data.ementa = childText(row, "td:nth-child(1)");
        data.dataApresentacao = childText(row, "td:nth-child(3)");
        data.autor = childText(row, "td:nth-child(4)");
        setLinkCamara(data, childAttr(row, "td:nth-child(5) a", "href"));
      },
    )),
  );

  return plp;
}

export async function extractSenadoMateria(materiaId: string): Promise<PLP> {
  const plp: PLP = { id: materiaId, files: [] };

  plp.files.push(
    ...(await extractPlpSenadoFileData(
      materiaId,
      "Destaques",
      `https://www25.senado.leg.br/web/atividade/materias/-/materia/${materiaId}`,
      (data, row) => {
        if (!row) return;
        setData(
          data,
          "identificacao",
          childText(row, ".sf-texto-materia--coluna-dados dl dd:nth-child(2) span"),
        );
        data.autor = childText(row, ".sf-texto-materia--coluna-dados dl dd:nth-child(4)");
        data.dataApresentacao = childText(row, ".sf-texto-materia--coluna-dados dl dd:nth-child(6)");
        data.ementa = childText(row, ".sf-texto-materia--coluna-dados dl dd:nth-child(8)");
        data.link = childAttr(row, ".sf-texto-materia--coluna-link > span > a", "href");
      },
    )),
  );

  return plp;
}

export async function extractPlp(proposicaoId: string, plpType: PlpType): Promise<PLP> {
  if (plpType === "SENADO") {
    return extractSenadoMateria(proposicaoId);
  }
  if (plpType === "CAMARA") {
    return extractCamaraPlp(proposicaoId);
  }
  throw new Error("invalid plp type");
}

export async function downloadPlpFile(file: PLPFileData): Promise<Uint8Array> {
  const response = await meada.scraper.get(file.link, { timeoutMs: 20_000 });
  return response.bytes();
}

# Pipeline de dados

Este documento descreve o fluxo de dados do **Fio da Meada**: da coleta de evidências até a construção do grafo de relações. Para o grafo detalhado de jobs (quais jobs ativam quais jobs), veja [jobs.md](jobs.md).

## Objetivo

O sistema transforma dados brutos de múltiplas fontes em um grafo de entidades e relações com proveniência rastreável:

```
Fonte → Loader → Evidência → Extractor → Artefato → Entidade → Relação → Grafo
```

Cada etapa produz registros no SurrealDB e, quando necessário, blobs no storage local.

## Visão geral

```mermaid
flowchart TB
    subgraph collect [Coleta]
        Loader["Loader plugin"]
        Evidence["Evidence + blob"]
    end

    subgraph dispatch [Dispatch]
        DispatchJob["dispatch_evidence\nMIME + config extractors"]
    end

    subgraph process [Processamento]
        RunExtractor["run_extractor\nprimary + heavy extractors"]
        Artifact["Artifact / evidências derivadas"]
    end

    subgraph rag [RAG]
        IndexEmb["index_embeddings\nchunk + embedding"]
    end

    subgraph graph [Grafo]
        Entity["extract_entities"]
        Relation["extract_relations"]
        Communities["update_graph"]
    end

    Source["Source config"] --> Loader
    Loader --> Evidence
    Evidence -->|"1 job por evidence"| DispatchJob
    DispatchJob --> RunExtractor
    RunExtractor --> Artifact
    Evidence -->|"text MIME"| IndexEmb
    Artifact --> IndexEmb
    IndexEmb --> Entity
    Entity --> Relation
    Relation --> Communities
    Artifact --> DispatchJob

    JobQueue["SurrealDB jobs"] -.-> Loader
    JobQueue -.-> DispatchJob
    JobQueue -.-> RunExtractor
    JobQueue -.-> IndexEmb
    Bus["Iggy / SurrealBus"] -.-> JobQueue
```

### Princípios

- **Loaders coletam** — não decidem a verdade do dado; apenas descobrem e registram evidências.
- **Extractors transformam** — leem evidências, produzem artefatos e evidências derivadas (filhas com `parent_evidence_id`)
- **Relações precisam de evidência** — toda relação no grafo aponta para a evidência ou artefato que a sustenta.
- **SurrealDB é a fonte de verdade** — estado de jobs, runs, evidências, artefatos e entidades.
- **Iggy transporta, SurrealDB decide** — a mensageria entrega oportunidade de execução; o claim e o estado ficam no banco.
- **Arquivos grandes ficam no storage** — blobs em `blobs/{sha256}`; a fila carrega apenas referências.

## Estado atual

| Fase | Status |
|------|--------|
| Coleta (loaders) | Implementado — `folder-loader`, `runtime-loader` |
| Dispatch (`dispatch_evidence`) | Implementado — roteamento MIME + config de extractors |
| Extração (`run_extractor`) | Implementado — `primary` (metadata, archive, pdf, regex) + ocr, html, spreadsheet, office, transcription |
| RAG (`index_embeddings`) | Implementado — chunking, BM25, embeddings, `/retrieve`, `/ask` |
| Grafo (GraphRAG) | Implementado — `extract_entities` / `extract_relations` (LLM mock/ollama), `update_graph`, API de grafo |

Fluxo implementado (coleta → dispatch → extração → RAG → grafo):

```mermaid
flowchart LR
    Source["Source config"] --> StartRun["start_loader_run"]
    StartRun --> LoadPage["load_pagination"]
    LoadPage --> Loader["loader plugin"]
    Loader --> Evidence["evidence + blob"]
    Evidence --> Dispatch["dispatch_evidence"]
    Dispatch --> RunExt["run_extractor"]
    RunExt --> Artifact["artifacts / evidências derivadas"]
    Evidence -->|"text MIME"| IndexEmb["index_embeddings"]
    Artifact --> IndexEmb
    IndexEmb --> ExtractEnt["extract_entities"]
    ExtractEnt --> ExtractRel["extract_relations"]
    ExtractRel --> UpdateGraph["update_graph"]
    Artifact --> Dispatch
```

### GraphRAG (implementado)

Após texto indexável estar disponível (evidência `text/plain`, derivada OCR/HTML/Office/transcription, ou artefato estruturado):

1. **`index_embeddings`** — resolve fontes, chunka, upserta `chunk` (BM25 + embedding); enfileira `extract_entities` por artefato quando `rag.graph.enabled`
2. **`extract_entities`** — estático (`static_entities`) → LLM single-shot → `mention`; enfileira `extract_relations` quando há ≥2 menções na evidência
3. **`extract_relations`** — estático (`static_relations`) → LLM single-shot ou agente investigador (N rodadas + tooling) → relações com proveniência (`ReviewStatus::Pending`, `metadata.investigation` quando investigador)
4. **`update_graph`** — detecção de comunidades + sumários LLM em `graph_community`

Consultas:

- `POST /cases/{id}/retrieve` — modos `keyword`, `semantic`, `hybrid`, `hybrid_graph`, `global_graph`
- `POST /cases/{id}/ask` — RAG enriquecido com facts do grafo e sumários de comunidade
- `GET /cases/{id}/entities`, `/relations`, `/graph/subgraph`, `/communities`

Testes de referência:

- Loader: [`load_worker.rs`](../crates/meada-worker/tests/load_worker.rs)
- Extractors / config: [`extractors_config_worker.rs`](../crates/meada-worker/tests/extractors_config_worker.rs)
- RAG: [`index_embeddings_worker.rs`](../crates/meada-worker/tests/index_embeddings_worker.rs)
- GraphRAG: [`graph_worker.rs`](../crates/meada-worker/tests/graph_worker.rs)
- Entities: [`extract_entities_worker.rs`](../crates/meada-worker/tests/extract_entities_worker.rs)
- Relations: [`extract_relations_worker.rs`](../crates/meada-worker/tests/extract_relations_worker.rs)
- Transcrição: [`transcription_extractor_worker.rs`](../crates/meada-worker/tests/transcription_extractor_worker.rs)

Configuração de extractors por caso: [config.md](config.md). Como criar plugins: [extractors.md](extractors.md).

## Fluxo do loader (implementado)

### 1. Trigger

O CLI (`meada run --folder` / `meada run --config`) ou testes publicam `StartLoaderRunMessage` no bus:

```rust
// payload: { case_id, source_id }
bus.publish(StartLoaderRunMessage(payload)).await?;
```

### 2. `start_loader_run`

Handler: [`crates/meada-worker/src/service/start_run.rs`](../crates/meada-worker/src/service/start_run.rs)

1. Valida que o `source` existe, está habilitado e pertence ao `case`.
2. Cria um `loader_run` no SurrealDB.
3. Cria a paginação root (`$$MEADA_ROOT_PAGINATION`).
4. Enfileira o primeiro job `load_pagination`.

### 3. `load_pagination`

Handler: [`crates/meada-worker/src/service/load_page.rs`](../crates/meada-worker/src/service/load_page.rs)

1. Carrega o `loader_run`, `source` e a paginação correspondente.
2. Resolve o loader via `resolve_loader()` (folder) ou `runtime-loader` (sources runtime).
3. Executa `Loader::load()` — o plugin descobre items e páginas filhas.
4. Persiste items como evidências via `persist_items()`.
5. Enfileira um job `load_pagination` para cada página filha descoberta.
6. Marca a paginação como completa.
7. Quando não há paginações ativas, completa o `loader_run`.

### 4. `persist_items`

Handler: [`crates/meada-worker/src/service/items.rs`](../crates/meada-worker/src/service/items.rs)

Para cada item coletado pelo loader:

- **Pastas / items vazios** — cria evidence com metadados, sem blob.
- **Arquivos** — calcula hash SHA-256, armazena bytes em `blobs/{sha256}`, cria evidence com referência ao storage.
- **Deduplicação** — ignora items cujo `source_key` já existe no case.

Após cada evidência criada:

- Enfileira `dispatch_evidence`
- Se MIME text (`is_text_mime`): enfileira `index_embeddings`

Extractors podem produzir evidências derivadas via `ExtractorSession::add_evidence`; o worker persiste com `parent_evidence_id` e enfileira o mesmo fluxo de dispatch.

## Evidências derivadas (implementado)

Extractors podem descobrir conteúdo embutido (anexo, arquivo em container, etc.) e registrá-lo como nova evidência filha:

1. Extractor chama `session.add_evidence(spec, bytes)` — `source_key` final: `{parent.source_key}::{spec.id}`
2. `run_extractor` persiste via `persist_derived_evidences` com `parent_evidence_id` da evidência processada
3. Para cada filha nova: `enqueue_dispatch_evidence` (+ `index_embeddings` se MIME text)

Teste de referência: [`crates/meada-worker/tests/derived_evidence_worker.rs`](../crates/meada-worker/tests/derived_evidence_worker.rs).

## Fase de dispatch (implementado)

Para cada evidência criada, a pipeline enfileira `dispatch_evidence`:

1. **Validar tipo de arquivo** — `mime_type` da evidence (com sniff em `persist_items`).
2. **Carregar config** — `case.metadata.extractors` (defaults se ausente).
3. **Consultar registry** — `extractors_for_mime(mime, config)` filtra extractors habilitados.
4. **Enfileirar `run_extractor`** — um job por extractor elegível.

O extractor **`primary`** é enfileirado por padrão. Ele lê o blob **uma vez** e executa handlers internos conforme o MIME:

- `metadata` — ExifTool → artefato METADATA
- `archive` — entradas → evidências derivadas
- `pdf` — texto e imagens → evidências derivadas
- `regex` — padrões em texto legível → artefatos

Handlers pesados (OCR, HTML, planilhas, Office, transcrição) ficam fora do primary e são enfileirados em paralelo via `dispatch_evidence`.

Detalhes de configuração: [config.md](config.md). Grafo de jobs: [jobs.md](jobs.md#dispatch_evidence).

## Indexação RAG (`index_embeddings`)

Handler: [`crates/meada-worker/src/service/index_embeddings.rs`](../crates/meada-worker/src/service/index_embeddings.rs)

### Gatilhos

| Origem | Condição | `artifact_id` |
|--------|----------|---------------|
| `persist_items` | MIME text da evidência | `None` |
| `persist_derived_evidences` | MIME text da filha | `None` |
| `persist_artifacts` | artefato html/office/spreadsheet | ID do artefato |

Skip se `rag.enabled == false` ou sem texto indexável.

### Escopo por árvore de evidências

O job carrega artefatos da evidência raiz **e de todos os descendentes** (`list_artifacts_for_evidence_tree` em [`artifacts.rs`](../crates/meada-db/src/artifacts.rs)). Isso permite indexar, por exemplo, matches de regex em evidências filhas quando o job roda na evidência pai.

### Fontes indexáveis

Resolvidas por [`resolve_indexable_sources`](../crates/meada-ai/src/sources.rs):

- **Body** — `body_text` ou blob decodificado para MIME text
- **Artefatos** — `RegexMatches`, `HtmlDocument`, `SpreadsheetDocument`, `OfficeDocument` (Metadata é ignorado)

### Encadeamento GraphRAG

Após upsert de chunks, se `rag.graph.enabled` e os chunks pertencem a um artefato → enfileira `extract_entities` para esse artefato. Chunks apenas de body (sem artefato) **não** disparam GraphRAG.

## Paginação do folder-loader

O [`folder-loader`](../crates/loaders/folder-loader/src/lib.rs) usa um modelo de árvore com duas chaves de paginação:

| Chave | Comportamento |
|-------|---------------|
| `DIR` | `read_dir` → items de pasta (metadados) + páginas filhas `DIR`/`FILE` |
| `FILE` | Lê bytes do arquivo via `add_item_from_reader` |

A paginação root usa a chave `$$MEADA_ROOT_PAGINATION` com cursor vazio, apontando para o diretório raiz configurado no `Source`.

Pastas produzem `ItemGroup::FOLDERS` (size=0, properties ricas). Arquivos produzem `ItemGroup::FILES` com conteúdo no blob storage.

## Jobs e bus

### Backends disponíveis

| Backend | Uso | Estado de jobs |
|---------|-----|----------------|
| `Memory` | Testes unitários, in-process | Fire-and-forget (broadcast) |
| `Iggy` | Broker externo (produção) | Transporte apenas; envelopes nos topics |
| `Surreal` | Default em testes E2E | Fila completa no SurrealDB (claim, retry, dead) |

### Ciclo de vida (SurrealBus)

```
Queued → Running (claim) → Completed | Skipped | Retrying | Dead
```

Implementação: [`crates/meada-db/src/jobs.rs`](../crates/meada-db/src/jobs.rs), [`crates/meada-bus/src/surreal/mod.rs`](../crates/meada-bus/src/surreal/mod.rs).

Workers registrados em [`context.rs`](../crates/meada-worker/src/context.rs):

- `StartLoaderRunConsumer`
- `LoadPaginationConsumer`
- `DispatchEvidenceConsumer`
- `RunExtractorConsumer`
- `IndexEmbeddingsConsumer`
- `ExtractEntitiesConsumer`
- `ExtractRelationsConsumer`
- `UpdateGraphConsumer`

## Storage

Arquivos grandes são armazenados fora do SurrealDB:

- **Caminho**: `blobs/{sha256}` (hash do conteúdo)
- **Backend**: Memory (testes) ou Filesystem (produção)
- **Metadados**: `mime_type`, `size`, `properties`, `source_key` ficam na tabela `evidence`

## Crates do workspace

| Crate | Responsabilidade |
|-------|------------------|
| `meada` | Facade — wiring de DB + bus + storage; `MeadaConfig::build()` |
| `meada-core` | Modelos de domínio, payloads de jobs, `RuntimeError`, paginação, config |
| `meada-db` | Acesso ao SurrealDB, schema embarcado, CRUD |
| `meada-bus` | Abstração `MessageBus`; backends Memory / Iggy / Surreal |
| `meada-storage` | Blob storage (Memory / Filesystem) |
| `meada-loader` | Trait `Loader`, `LoaderSession`, paginação, erros |
| `meada-extractor` | Trait `Extractor`, `ExtractorSession`, artefatos |
| `meada-worker` | Consumers de jobs (pipeline completa) |
| `meada-ai` | Chunking, embeddings, extraction, RAG retrieve/ask |
| `meada-graph` | GraphRAG — traversal, comunidades, graph retrieve |
| `meada-server` | API HTTP + UI embutida + MCP |
| `meada-mcp` | MCP server (tools delegando para meada-api) |
| `meada-cli` | CLI — `meada run` com TUI |
| `meada-runtime` | Runtime Deno/JS para scripts de normalização |
| `folder-loader` | Plugin de loader para filesystem |
| `runtime-loader` | Plugin de loader para sources runtime (scripts) |
| `primary-extractor` | Extractor unificado (metadata, pdf, archive, regex em 1 read) |
| `metadata-extractor` | Handler interno do primary |
| `archive-extractor` | Handler interno do primary |
| `pdf-extractor` | Handler interno do primary |
| `regex-extractor` | Handler interno do primary |
| `ocr-extractor` | OCR de imagens → evidência derivada text/plain |
| `html-extractor` | Parse HTML → derivada text/plain + artefato |
| `spreadsheet-extractor` | Planilhas xlsx/ods/csv → derivada + artefato |
| `office-extractor` | Documentos docx/odt → derivada + artefato |
| `transcription-extractor` | Áudio/vídeo → derivada text/plain (opt-in, disabled por default) |

## Próximos passos

- Hot-reload de config de extractors
- Resolução/merge manual de entidades duplicadas
- Louvain / comunidades hierárquicas (além de connected components)
- `fetch_evidence` para loaders HTTP/API

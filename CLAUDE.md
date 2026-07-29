# CLAUDE.md

Guia de contexto para assistentes de IA trabalhando neste repositório.

## O que é o projeto

**Fio da Meada** é um sistema open source em Rust para coleta, processamento e análise de evidências a partir de múltiplas fontes (filesystem, HTTP, APIs, PDFs, imagens). O objetivo é transformar dados brutos em entidades, relações e grafos com proveniência rastreável. Roda embarcado, com SurrealDB embedded e poucas dependências externas.

## Stack

- **Rust** (edition 2024), **Tokio** (async)
- **SurrealDB embedded** — banco, grafo, metadados, fila de jobs
- **Iggy** — mensageria (transporte de jobs)
- **Storage local** — blobs grandes (`blobs/{sha256}`)
- **Plugins** — loaders e extractors em crates separados

## Estrutura do workspace

```
crates/
├── meada/              # Facade — MeadaConfig, wiring DB + bus + storage
├── meada-core/         # Modelos, payloads de jobs, RuntimeError
├── meada-db/           # SurrealDB, schema, CRUD
├── meada-bus/          # MessageBus (Memory / Iggy / Surreal)
├── meada-storage/      # Blob storage
├── meada-loader/       # Trait Loader
├── meada-extractor/    # Trait Extractor
├── meada-worker/       # Job consumers
├── meada-cli/          # CLI — `meada run` com TUI (MVP)
├── meada-runtime/      # Runtime Deno/JS
├── meada-ai/           # Chunking, embeddings, extraction, RAG retrieve/ask
├── meada-graph/        # GraphRAG — resolução, traversal, comunidades, graph retrieve
├── meada-mcp/          # MCP server (tools delegando para meada-api)
├── loaders/
│   ├── folder-loader/  # Plugin filesystem
│   └── runtime-loader/ # Plugin runtime (scripts)
└── extractors/
    ├── primary-extractor/   # Extração unificada (1 read_bytes)
    ├── metadata-extractor/
    ├── pdf-extractor/
    ├── archive-extractor/
    ├── regex-extractor/
    ├── ocr-extractor/
    ├── html-extractor/
    ├── spreadsheet-extractor/
    ├── office-extractor/
    └── transcription-extractor/
```

Crates planejados no README mas **não existentes ou parciais**: nenhum crate crítico pendente para GraphRAG MVP.

## Princípios inegociáveis

- **SurrealDB é a fonte de verdade** — jobs, evidências, artefatos, entidades, relações
- **Iggy transporta, SurrealDB decide** — mensagens pequenas; claim e estado no banco
- **Blobs ficam no storage, não na fila** — fila carrega `job_id`, `kind`, referências
- **Loaders coletam** — não interpretam dados; apenas descobrem evidências
- **Extractors transformam** — leem evidências, produzem artefatos e evidências derivadas (com `parent_evidence_id`)
- **Relações precisam de evidência** — toda relação aponta para prova rastreável
- **LLM sugere, não decide** — retorna candidatos estruturados com confiança e referência

## Pipeline

Visão geral: [docs/pipeline.md](docs/pipeline.md)
Grafo de jobs: [docs/jobs.md](docs/jobs.md)

**Hoje (implementado):**
```
publish → … → index_embeddings → extract_entities → extract_relations → update_graph
```

O primary combina metadata, pdf, archive e regex em um job por evidência (1 `read_bytes`). OCR, HTML, planilhas, Office e transcrição rodam como jobs separados. Evidências derivadas reentram em `dispatch_evidence` → primary (com skip de handlers quando aplicável). `index_embeddings` indexa a árvore da evidência (raiz + descendentes) e encadeia GraphRAG a partir de chunks de artefato.

## Estado da implementação

| Componente | Status |
|------------|--------|
| Loader pipeline (`folder-loader`) | Implementado, teste E2E |
| SurrealBus (fila no DB) | Implementado |
| Iggy bus | Implementado |
| `dispatch_evidence` | Implementado |
| `run_extractor` workers | Implementado |
| RAG (`index_embeddings`, chunks, `/retrieve`, `/ask`) | Implementado |
| GraphRAG (`extract_entities`, `extract_relations`, `update_graph`, API grafo) | Implementado (mock/ollama) |
| Primary extractor + plugins (metadata, pdf, archive, regex) | Implementado, wired no worker |
| OCR extractor (`ocr-extractor`, Tesseract) | Implementado — `image/*` → derivada text/plain → regex |
| HTML extractor (`html-extractor`) | Implementado — `text/html` → derivada + artefato |
| Spreadsheet extractor (`spreadsheet-extractor`) | Implementado — `xlsx`/`ods`/`csv` → derivada + artefato |
| Office extractor (`office-extractor`) | Implementado — `docx`/`odt` → derivada + artefato |
| Transcription extractor (`transcription-extractor`) | Implementado — `audio/*`/`video/*` → derivada text/plain (opt-in, disabled por default) |
| Entidades / grafo / LLM | GraphRAG implementado (extraction mock/ollama, API grafo) |
| CLI (`meada-cli`) | MVP: `meada run --folder` com TUI ratatui |
| Server / API | Implementados (`meada-server`, `meada-api`) |
| MCP server (`/mcp`) | Implementado (`meada-mcp`, Streamable HTTP) |

## Como rodar testes

```bash
cargo test -p primary-extractor     # primary + handlers
cargo test -p ocr-extractor         # OCR unitário
cargo test -p spreadsheet-extractor  # planilhas unitário
cargo test -p office-extractor      # Office unitário
cargo test -p meada-ai              # chunking + extraction
cargo test -p meada-worker --test graph_worker  # GraphRAG E2E
cargo test -p meada-mcp --lib       # MCP tools
cargo test -p meada-server --test mcp  # MCP HTTP smoke test
cargo test -p meada-worker --test index_embeddings_worker
cargo test -p meada-worker --test transcription_extractor_worker
cargo test -p meada-worker          # loader + primary + OCR/HTML/planilhas/Office E2E
cargo test -p meada                 # facade + bus E2E
cargo test -p folder-loader         # loader unitário
cargo test -p metadata-extractor
cargo test -p meada-db
cargo test -p meada-cli             # CLI args smoke test
cargo run -p meada-cli -- run --folder /path/to/data   # pipeline + TUI
```

## Convenções de código

- **Modelos de domínio** em `meada-core/src/models/`
- **Schema SurrealDB** em `meada-db/database/schema/` (1:1 com modelos Rust)
- **Plugins de loader** em `crates/loaders/`, implementam `meada_loader::Loader`
- **Plugins de extractor** em `crates/extractors/`, implementam `meada_extractor::Extractor`
- **Workers/consumers** em `meada-worker/src/consumers/` + handlers em `service/`
- **Registry de loaders** em `meada-worker/src/registry.rs` (`resolve_loader`)
- Seguir padrões existentes; diffs mínimos; sem over-engineering

## O que evitar

- Não assumir que a pipeline está incompleta — coleta, dispatch, extractors, RAG e GraphRAG estão implementados
- Não colocar blobs ou conteúdo grande na mensageria
- Não criar commits ou PRs sem pedido explícito
- Não editar o git config
- Não documentar crates inexistentes como se existissem

## Referências rápidas

- Schema DB: [crates/meada-db/database/schema/README.md](crates/meada-db/database/schema/README.md)
- Payloads de jobs: [crates/meada-core/src/models/job_payloads/mod.rs](crates/meada-core/src/models/job_payloads/mod.rs)
- Teste E2E loader: [crates/meada-worker/tests/load_worker.rs](crates/meada-worker/tests/load_worker.rs)
- Visão do projeto: [README.md](README.md)
- MCP server: [docs/mcp.md](docs/mcp.md)

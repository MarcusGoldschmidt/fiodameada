# Configuração de casos

Este documento descreve o arquivo YAML usado com `meada run --config` e a seção `extractors:` para habilitar/desabilitar extractors e ajustar suas opções.

## Visão geral

| Seção | Propósito |
|-------|-----------|
| `database` | Conexão SurrealDB (local embutido ou servidor remoto) e diretório de blobs |
| `case` | Nome, descrição e metadados livres do caso |
| `sources` | Loaders (folder, runtime) e parâmetros de coleta |
| `extractors` | Extractors habilitados e configuração por plugin |
| `rag` | Chunking, embeddings, retrieval híbrido e geração RAG |

Exemplo mínimo: [`configs/example.yaml`](../configs/example.yaml).

```bash
meada run --config configs/example.yaml
```

`database.data_dir` no YAML tem precedência sobre `--data-dir` da CLI. Quando `database:` é omitido, usa `--data-dir` (default `fiodameada-db`).

```bash
meada explore --config configs/example.yaml
```

## Seção `database`

Opcional. Controla onde o SurrealDB e os blobs ficam.

```yaml
# Local embutido (SurrealKV em {data_dir}/db)
database:
  kind: local
  data_dir: ./fiodameada-db
  namespace: meada
  database: main

# Servidor SurrealDB remoto (ex.: docker compose)
database:
  kind: remote
  url: ws://localhost:8000
  username: root
  password: meada
  data_dir: ./fiodameada-db
  namespace: meada
  database: main
```

| Campo | Default | Descrição |
|-------|---------|-----------|
| `kind` | — | `local` (embutido) ou `remote` (WebSocket) |
| `data_dir` | CLI `--data-dir` | Raiz com `blobs/`; em `local`, também `db/` embutido |
| `namespace` | `meada` | Namespace SurrealDB |
| `database` | `main` | Database SurrealDB |
| `url` | — | Endpoint remoto (`ws://` ou `wss://`); obrigatório em `remote` |
| `username` | `SURREALDB_USER` | Credencial root; fallback de variável de ambiente |
| `password` | `SURREALDB_PASS` | Credencial root; fallback de variável de ambiente |

**Precedência:** `database.data_dir` no YAML sobrescreve `--data-dir` da CLI. Blobs ficam sempre em `{data_dir}/blobs` no disco local, mesmo com `kind: remote`.

**Comandos:** `meada run --config` e `meada explore --config` leem a seção `database`. Sem `--config`, ambos usam `--data-dir` com SurrealKV embutido.

## Modo `--folder`

`meada run --folder /path/to/data` cria um caso sem arquivo YAML. Nesse modo, **todos os extractors ficam habilitados com valores padrão** (equivalente a omitir a seção `extractors`).

## Onde a config fica armazenada

Na criação do caso, a seção `extractors` é serializada em `case.metadata.extractors` no SurrealDB. Workers leem essa config em:

- **`dispatch_evidence`** — decide quais extractors enfileirar para cada MIME
- **`run_extractor`** — passa sub-configs (regex, PDF, archive) ao plugin

A config **não é recarregada em caliente** durante um run. Alterações exigem recriar o caso ou atualizar `metadata` manualmente.

## Seção `extractors`

Todos os campos são opcionais. Valores omitidos usam os defaults (extractors habilitados).

```yaml
extractors:
  primary:
    enabled: true
  metadata:
    enabled: true
  archive:
    enabled: true
    max_entries: 10000
    max_entry_bytes: 536870912   # 512 MiB
  pdf:
    enabled: true
    extract_text: true
    extract_images: true
  regex:
    enabled: true
    disabled_groups: [bitcoin, ethereum]
    custom_groups:
      - id: invoice
        group: INVOICE
        pattern: 'INV-\d{6}'
        post_process: ./scripts/invoice.ts
  ocr:
    enabled: true
    languages: por+eng
    # tessdata_dir: /opt/homebrew/share/tessdata
    max_image_bytes: 52428800   # 50 MiB
```

### `primary`

Extractor unificado enfileirado por `dispatch_evidence`. Faz **um** `read_bytes` por evidência e executa handlers internos conforme o MIME (metadata, pdf, archive, regex). Processamentos pesados (OCR) ficam como extractors separados no dispatch.

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Quando `false`, nenhum job `run_extractor { primary }` é enfileirado |

Handlers internos respeitam as sub-configs abaixo (`metadata`, `pdf`, `archive`, `regex`).

Evidências derivadas sintéticas podem pular handlers via `properties.primary_skip_handlers` (ex.: texto extraído de PDF pula metadata).

### `metadata`

Roda ExifTool como handler interno do primary (ou via extractor standalone em testes).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Habilita handler metadata dentro do primary |

### `archive`

Extrai entradas de ZIP, TAR, GZIP, 7z, RAR, etc., como evidências derivadas.

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Habilita handler archive dentro do primary |
| `max_entries` | `10000` | Máximo de entradas por invocação |
| `max_entry_bytes` | `536870912` | Tamanho máximo descomprimido por entrada (bytes) |

### `pdf`

Extrai texto e imagens embutidas de PDFs como evidências derivadas (`text/plain`, `image/*`).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Habilita handlers pdf dentro do primary |
| `extract_text` | `true` | Emite evidência derivada `text` |
| `extract_images` | `true` | Emite evidências derivadas `image/{index}` |

Evidências derivadas de PDF reentram no pipeline (`dispatch_evidence` → primary na filha; texto PDF pula metadata e roda regex).

### `regex`

Busca padrões em MIMEs legíveis (`text/*`, JSON, XML, etc.) e produz artefatos agrupados (CPF, EMAIL, …).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Habilita handler regex dentro do primary para MIMEs legíveis |
| `disabled_groups` | `[]` | IDs de grupos builtin ou custom a ignorar |
| `custom_groups` | `[]` | Padrões adicionais |

**Grupos builtin** (IDs): `credit_card`, `email`, `url`, `ip_address`, `mac_address`, `money`, `bitcoin`, `ethereum`, `monero`, `ripple`, `cpf`, `cnpj`, `telefone`, `cep`, `rg`.

CPF, CNPJ, telefone e CEP usam scripts de pós-processamento embutidos no binário (fonte em `extractors/scripts/regex/`).

#### `custom_groups`

```yaml
custom_groups:
  - id: invoice          # identificador único (pode ir em disabled_groups)
    group: INVOICE       # nome do artifact_group
    pattern: 'INV-\d{6}'
    post_process: ./scripts/invoice.ts   # opcional; script Deno de normalização
```

Caminhos relativos em `post_process` são resolvidos em relação ao diretório do arquivo YAML do caso (mesmo comportamento de `sources[].path`).

### `ocr`

Extrai texto de evidências `image/*` (nativas ou derivadas de PDF/archive) via OCR. Emite evidência derivada `text/plain` que reentra no pipeline (primary → regex na filha).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Enfileira `run_extractor { ocr }` para MIMEs `image/*` |
| `languages` | `por+eng` | Idiomas Tesseract (separados por `+`) |
| `tessdata_dir` | — | Diretório `tessdata` customizado (senão usa instalação do sistema) |
| `max_image_bytes` | `52428800` | Tamanho máximo da imagem para OCR (50 MiB) |

Requer Tesseract instalado no sistema (`brew install tesseract` no macOS). Evidências derivadas de OCR definem `primary_skip_handlers: ["metadata"]` na filha `text`, igual ao PDF.

### `html`

Parse genérico de evidências `text/html` já persistidas (arquivos `.html`, HTML de archives, snapshots). Job separado do primary; emite texto limpo como evidência derivada e artefato estruturado (title, meta, links).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Enfileira job `html` em paralelo ao primary para `text/html` |
| `extract_text` | `true` | Emite evidência derivada `text` (`text/plain`) para regex/FTS |
| `extract_structure` | `true` | Emite artefato `html:document` com title, meta e links |
| `max_bytes` | `10485760` | Tamanho máximo do HTML a parsear (10 MiB) |

Quando `extract_text` está habilitado, o primary **não** roda regex no markup cru — regex roda na filha `text/plain`.

### `spreadsheet`

Parse de planilhas (`xlsx`, `ods`, `csv`). Job separado do primary; emite texto tabular como evidência derivada e artefato estruturado (abas e células).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Enfileira job `spreadsheet` para MIMEs de planilha |
| `extract_text` | `true` | Emite evidência derivada `text` (`text/plain`) para regex/FTS |
| `extract_structure` | `true` | Emite artefato `spreadsheet:document` com abas e células |
| `max_bytes` | `52428800` | Tamanho máximo do arquivo (50 MiB) |
| `max_sheets` | `50` | Máximo de abas por workbook |
| `max_rows` | `10000` | Máximo de linhas por aba |
| `max_cols` | `256` | Máximo de colunas por linha |

Quando `extract_text` está habilitado, o primary **não** roda regex no CSV cru.

### `office`

Parse de documentos Office modernos (`docx`, `odt`). Job separado do primary; emite parágrafos como evidência derivada e artefato estruturado.

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `true` | Enfileira job `office` para MIMEs docx/odt |
| `extract_text` | `true` | Emite evidência derivada `text` (`text/plain`) para regex/FTS |
| `extract_structure` | `true` | Emite artefato `office:document` com parágrafos |
| `max_bytes` | `20971520` | Tamanho máximo do documento (20 MiB) |

### `transcription`

Transcreve evidências `audio/*` e `video/*` via API Whisper-compatível. Emite evidência derivada `text/plain` que reentra no pipeline (primary → regex na filha).

| Campo | Default | Descrição |
|-------|---------|-----------|
| `enabled` | `false` | Enfileira `run_extractor { transcription }` para MIMEs audio/video |
| `base_url` | `http://localhost:8001/v1` | URL base da API (Speaches/Whisper) |
| `api_key` | `not-empty` | Chave de API (obrigatória pelo contrato HTTP) |
| `model` | `Systran/faster-whisper-small` | Modelo Whisper |
| `language` | `pt` | Idioma da transcrição |
| `response_format` | `json` | Formato de resposta da API |
| `max_media_bytes` | `104857600` | Tamanho máximo do arquivo (100 MiB) |
| `timeout_secs` | `600` | Timeout HTTP (10 min) |

Requer serviço de transcrição rodando (ex.: `docker compose up -d whisper`). Ver [docker.md](docker.md).

## Roteamento MIME → extractors

O mapeamento está em [`registry.rs`](../crates/meada-worker/src/registry.rs) (`extractors_for_mime`). A config filtra por `enabled` em cada extractor:

| MIME | Jobs enfileirados (se habilitados) | Handlers do primary |
|------|-------------------------------------|---------------------|
| `text/html` | primary, html | metadata (regex na filha `text/plain`) |
| `text/csv`, `xlsx`, `ods` | primary, spreadsheet | metadata (regex na filha `text/plain`) |
| `docx`, `odt` | primary, office | metadata (regex na filha `text/plain`) |
| `image/*` | primary, ocr | metadata (regex na filha OCR) |
| `audio/*`, `video/*` | primary, transcription | metadata (regex na filha; transcription disabled por default) |
| `application/pdf` | primary | metadata, pdf |
| Arquivos compactados | primary | metadata, archive |
| Texto legível (`text/plain`, json, xml, …) | primary | metadata, regex |
| Demais | primary | metadata |

Se `primary.enabled` for `false`, o primary não roda; extractors standalone (`ocr`, `html`, `spreadsheet`, `office`, `transcription`) ainda enfileiram quando habilitados.

## Tipos Rust

Definições Rust: [`meada-core/src/config/database.rs`](../crates/meada-core/src/config/database.rs) (`DatabaseConfig`).

Definições em [`meada-core/src/config/extractors.rs`](../crates/meada-core/src/config/extractors.rs):

- `ExtractorsConfig`
- `MetadataExtractorConfig`, `ArchiveExtractorConfig`, `PdfExtractorConfig`, `RegexExtractorConfig`, `OcrExtractorConfig`, `HtmlExtractorConfig`, `SpreadsheetExtractorConfig`, `OfficeExtractorConfig`, `TranscriptionExtractorConfig`

Para criar novos extractors e registrá-los, veja [extractors.md](extractors.md).

## Seção `rag`

Persistida em `case.metadata.rag`. Controla chunking, embeddings, busca híbrida e geração.

```yaml
rag:
  enabled: true
  chunking:
    max_tokens: 512
    overlap: 64
  embedding:
    provider: mock        # mock | ollama
    base_url: http://localhost:11434
    model: nomic-embed-text
    dimensions: 768
    # Com provider=ollama: baixe o modelo antes de indexar (`ollama pull nomic-embed-text`).
    # O worker chama POST /api/embed (não o legado /api/embeddings).
  retrieval:
    bm25_weight: 1.0
    vector_weight: 1.0
  generation:
    provider: mock
    model: llama3.2
    temperature: 0.1
  graph:
    enabled: true
    extraction:
      provider: mock        # mock | ollama
      static_enabled: true  # extração determinística antes do LLM (default: true)
      model: llama3.2
      investigator:
        enabled: true       # ativo com mock ou ollama quando provider suporta investigador
        max_rounds: 3       # rodadas máximas de reasoning + tooling
        top_k: 5            # chunks por chamada retrieve_chunks
    communities:
      min_size: 3
      summary_max_tokens: 512
    retrieval:
      graph_hops: 2
      community_top_k: 3
      chunk_weight: 1.0
      graph_weight: 0.8
      community_weight: 0.6
```

Com `embedding.provider: ollama`, o Ollama precisa estar rodando e o modelo deve estar baixado (`ollama pull <model>`). O worker usa `POST /api/embed` com o campo `input` (o endpoint legado `/api/embeddings` não é suportado em versões recentes do Ollama).

Workers:

- **`index_embeddings`** — chunka texto indexável, persiste em `chunk`, gera embedding; encadeia `extract_entities` **somente para chunks de artefato** (não body-only)
- **`extract_entities`** — fluxo híbrido: (1) `static_entities` de artefatos regex/metadata/html/office/path → `mention` com `extractor: static`; (2) LLM single-shot (mock/ollama) com contexto RAG e dedup de entidades estáticas → `mention` com `extractor: llm`; enfileira `extract_relations` quando `mentions >= 2`
- **`extract_relations`** — fluxo híbrido: (1) `static_relations` (estrutural, metadata, regex co-ocorrência, léxico) → relações com `extractor: static`; (2) LLM ou agente investigador (mock/ollama, `investigator.max_rounds`) com tools: `retrieve_chunks`, `search_evidences`, `get_artifact`, `get_evidence`, `list_relations`, `get_subgraph`, `list_mentions`, `list_artifacts`
- **`update_graph`** — comunidades + sumários em `graph_community`

### Regras de extração estática

**Entidades** (`static_entities`): regex CPF/CNPJ/EMAIL/TELEFONE/CEP/MONEY/URL; metadata Author/Company; HTML author/title; Office CNPJ; filename do `source_key`.

**Relações** (`static_relations`):

| Tier | Exemplos de regra |
|------|-------------------|
| Estrutural | `evidence.parent_child`, `archive.entry`, `path.folder` |
| Metadata/HTML/Office | `metadata.author`, `html.link`, `office.cnpj` |
| Regex co-ocorrência | `regex.cpf_cnpj`, `regex.email_cnpj`, `regex.cep_mention` |
| Léxico | `lexical.span` (works at / trabalha / possui / …) |

API:

- `POST /api/v1/cases/{id}/retrieve` — `keyword` | `semantic` | `hybrid` | `hybrid_graph` | `global_graph`
- `POST /api/v1/cases/{id}/ask` — RAG + contexto de grafo quando `graph.enabled`
- `GET /api/v1/cases/{id}/entities` — lista entidades
- `GET /api/v1/cases/{id}/entities/{eid}` — detalhe + mentions
- `GET /api/v1/cases/{id}/relations` — relações (`?kind=`, `?review_status=`)
- `GET /api/v1/cases/{id}/graph/subgraph?entity_id=&depth=2`
- `GET /api/v1/cases/{id}/communities` — comunidades com sumários

Crates: [`meada-ai`](../crates/meada-ai/) (extraction, retrieve), [`meada-graph`](../crates/meada-graph/) (traversal, comunidades, graph retrieve).

Definições Rust: [`meada-core/src/config/rag.rs`](../crates/meada-core/src/config/rag.rs).

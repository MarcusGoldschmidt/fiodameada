# Grafo de jobs

Este documento responde à pergunta **"quais jobs ativam quais jobs"**. Para o fluxo de dados e conceitos gerais, veja [pipeline.md](pipeline.md).

---

## Jobs implementados

A pipeline completa está implementada: coleta, dispatch, extração, indexação RAG e GraphRAG. **8 job kinds** têm consumers registrados no worker; **9 consumers** no total (um por topic, exceto que cada consumer mapeia 1:1 com um kind).

### Diagrama

```mermaid
flowchart TD
    Trigger["Trigger externo\n(bus.publish)"] -->|"1x"| StartRun["start_loader_run"]
    StartRun -->|"1x root"| LoadPage["load_pagination"]
    LoadPage -->|"Nx filhos"| LoadPage
    LoadPage -->|"inline"| Persist["persist_items\n→ evidence + blob"]
    Persist -->|"1x por evidence"| Dispatch["dispatch_evidence"]
    Persist -->|"text MIME"| IndexEmb["index_embeddings"]
    Dispatch -->|"0–N×"| RunExt["run_extractor"]
    RunExt -->|"inline"| Artifacts["persist_artifacts"]
    RunExt -->|"inline"| Derived["persist_derived_evidences"]
    Derived --> Dispatch
    Derived -->|"text MIME"| IndexEmb
    Artifacts -->|"html/office/spreadsheet"| IndexEmb
    IndexEmb -->|"artifact chunks + graph.enabled"| ExtractEnt["extract_entities"]
    ExtractEnt --> ExtractRel["extract_relations"]
    ExtractRel --> UpdateGraph["update_graph"]
    LoadPage -->|"quando active_paginations = 0"| CompleteRun["complete_loader_run\n(estado DB, sem job)"]
```

### Ordem canônica (UI e monitoramento)

```
start_loader_run → load_pagination → dispatch_evidence → run_extractor
→ index_embeddings → extract_entities → extract_relations → update_graph
```

### Tabela de ativação

| Job | Topic | Ativado por | Ativa | Handler |
|-----|-------|-------------|-------|---------|
| `start_loader_run` | `start_loader_run` | publish externo (CLI/teste) | 1× `load_pagination` (root) | `handle_start_loader_run` |
| `load_pagination` | `load_pagination` | `start_loader_run` ou outro `load_pagination` | N× `load_pagination` (páginas filhas); inline `persist_items` | `handle_load_pagination` |
| `dispatch_evidence` | `dispatch_evidence` | `persist_items`, `persist_derived_evidences` | 0–N× `run_extractor` | `handle_dispatch_evidence` |
| `run_extractor` | `run_extractor` | `dispatch_evidence` | inline `persist_artifacts`; inline `persist_derived_evidences` | `handle_run_extractor` |
| `index_embeddings` | `index_embeddings` | `persist_items` (text MIME), `persist_derived_evidences` (text MIME), `persist_artifacts` (html/office/spreadsheet) | chunks no DB; 0–N× `extract_entities` (por artefato) | `handle_index_embeddings` |
| `extract_entities` | `extract_entities` | `index_embeddings` (chunks de artefato + `graph.enabled`) | 0–1× `extract_relations` | `handle_extract_entities` |
| `extract_relations` | `extract_relations` | `extract_entities` | 0–1× `update_graph` | `handle_extract_relations` |
| `update_graph` | `update_graph` | `extract_relations` | — (rebuild de comunidades no DB) | `handle_update_graph` |

### Consumers registrados

Em [`context.rs`](../crates/meada-worker/src/context.rs) (`register_worker_consumers`):

| Consumer | Topic |
|----------|-------|
| `StartLoaderRunConsumer` | `start_loader_run` |
| `LoadPaginationConsumer` | `load_pagination` |
| `DispatchEvidenceConsumer` | `dispatch_evidence` |
| `RunExtractorConsumer` | `run_extractor` |
| `IndexEmbeddingsConsumer` | `index_embeddings` |
| `ExtractEntitiesConsumer` | `extract_entities` |
| `ExtractRelationsConsumer` | `extract_relations` |
| `UpdateGraphConsumer` | `update_graph` |

### Payloads

Definidos em [`job_payloads/mod.rs`](../crates/meada-core/src/models/job_payloads/mod.rs):

```rust
pub struct StartLoaderRunPayload {
    pub case_id: String,
    pub source_id: String,
}

pub struct LoadPaginationPayload {
    pub case_id: String,
    pub loader_run_id: String,
    pub pagination_key: String,
}

pub struct DispatchEvidencePayload {
    pub case_id: String,
    pub evidence_id: String,
    pub parent_evidence_id: Option<String>,
}

pub struct RunExtractorPayload {
    pub case_id: String,
    pub evidence_id: String,
    pub extractor_kind: ExtractorKind,
}

pub struct IndexEmbeddingsPayload {
    pub case_id: String,
    pub evidence_id: String,
    pub artifact_id: Option<String>,
}

pub struct ExtractEntitiesPayload {
    pub case_id: String,
    pub artifact_id: String,
}

pub struct ExtractRelationsPayload {
    pub case_id: String,
    pub artifact_id: String,
}

pub struct UpdateGraphPayload {
    pub case_id: String,
    pub relation_ids: Vec<String>,
}
```

### `dispatch_evidence`

**1 job por evidência criada.** Não executa extractors — apenas roteia:

1. Carrega `case.metadata.extractors` e valida `parent_evidence_id`.
2. Usa `mime_type` da evidence (resolvido em `persist_items` via sniff).
3. Consulta `extractors_for_mime(mime, config)` em [`registry.rs`](../crates/meada-worker/src/registry.rs).
4. Enfileira um `run_extractor` por extractor elegível e habilitado.

**Roteamento MIME → jobs enfileirados:**

| MIME | Jobs (se habilitados) | Handlers dentro do `primary` |
|------|----------------------|------------------------------|
| `text/html` | primary, html | metadata (regex na filha `text/plain`) |
| `text/csv`, xlsx, ods | primary, spreadsheet | metadata (regex na filha) |
| docx, odt | primary, office | metadata (regex na filha) |
| `image/*` | primary, ocr | metadata (regex na filha OCR) |
| `audio/*`, `video/*` | primary, transcription | metadata (regex na filha) |
| `application/pdf` | primary | metadata, pdf |
| Arquivos compactados | primary | metadata, archive |
| Texto legível | primary | metadata, regex |
| Demais | primary | metadata |

> **Nota:** `metadata`, `archive`, `pdf` e `regex` **não** são enfileirados como jobs separados. Rodam como handlers internos do `primary` (1 `read_bytes` por evidência). Ver [`primary-extractor/src/dispatch.rs`](../crates/extractors/primary-extractor/src/dispatch.rs).

**Skip:** sem conteúdo (`size=0` sem blob), MIME desconhecido, nenhum extractor habilitado (completa OK), mismatch de `parent_evidence_id` (fatal).

#### Exemplos

```
Evidence (application/pdf)
  └─► dispatch_evidence
        └─► run_extractor { kind: primary }
              └─ handlers internos: metadata → pdf (texto + imagens derivadas)

Evidence (image/jpeg)
  └─► dispatch_evidence
        ├─► run_extractor { kind: primary }
        └─► run_extractor { kind: ocr }
              └─ derivada text/plain → dispatch → primary (regex)

Evidence (text/html)
  └─► dispatch_evidence
        ├─► run_extractor { kind: primary }
        └─► run_extractor { kind: html }
              └─ derivada text/plain → dispatch → primary (regex)

Evidence (inode/directory, size=0)
  └─► dispatch_evidence → skipped (sem blob, sem extractors)
```

### `index_embeddings`

Gatilhos (em [`items.rs`](../crates/meada-worker/src/service/items.rs), [`derived_evidences.rs`](../crates/meada-worker/src/service/derived_evidences.rs), [`artifacts.rs`](../crates/meada-worker/src/service/artifacts.rs)):

| Origem | Condição | `artifact_id` no payload |
|--------|----------|--------------------------|
| `persist_items` | MIME text (`is_text_mime`) | `None` (árvore completa) |
| `persist_derived_evidences` | MIME text da filha | `None` |
| `persist_artifacts` | artefato html/office/spreadsheet | ID do artefato criado |

**Comportamento:**

- Skip se `rag.enabled == false` ou sem texto indexável.
- Carrega artefatos da **árvore** da evidência (`list_artifacts_for_evidence_tree` — raiz + descendentes).
- Chunka fontes (body, blob text, artefatos regex/html/spreadsheet/office) → upserta `chunk` (BM25 + embedding).
- Remove chunks obsoletos por escopo de artefato.
- Se `rag.graph.enabled` e chunks pertencem a um artefato → enfileira `extract_entities` para esse artefato.

### `update_graph`

O payload inclui `relation_ids`, mas o handler **ignora** esse campo hoje: a cada execução, apaga todas as `graph_community` do case e reconstrói comunidades (connected components) com sumários LLM.

### Detalhes do loader

**`persist_items` enfileira `dispatch_evidence`** (e opcionalmente `index_embeddings` para MIME text). Evidências derivadas de extractors disparam o mesmo fluxo após `persist_derived_evidences`.

**`load_pagination` faz fan-out recursivo.** Cada página descoberta pelo loader vira um novo job via `enqueue_load_pagination`:

```110:116:crates/meada-worker/src/service/load_page.rs
                enqueue_load_pagination(
                    ctx,
                    &case_id,
                    &loader_run_id,
                    &page.storage_key(),
                )
                .await?;
```

**Conclusão do run não é um job.** `try_complete_loader_run` verifica `count_active_loader_paginations == 0` e chama `complete_loader_run` no DB.

### Exemplo concreto (folder-loader)

Dado um diretório:

```
/root/
├── subdir/
│   └── file.txt
└── root.pdf
```

Sequência de jobs:

```
1. publish → start_loader_run
2. start_loader_run → load_pagination (root: $$MEADA_ROOT_PAGINATION)
3. load_pagination (root) → load_pagination (DIR:subdir)
                         → load_pagination (FILE:subdir/file.txt)
                         → load_pagination (FILE:root.pdf)
4. load_pagination (FILE:*) → persist_items → evidence + blob
                            → dispatch_evidence → run_extractor (primary)
5. load_pagination (DIR:*)  → persist_items → evidence (pasta, size=0)
6. text/plain → index_embeddings (em paralelo ao dispatch)
7. Quando todas as paginações completam → complete_loader_run
```

---

## Jobs reservados / legado

Payloads definidos em `meada-core`, **sem consumers** registrados:

| Kind | Status | Notas |
|------|--------|-------|
| `fetch_evidence` | Reservado | Loaders HTTP/API futuros: busca remota → evidence → dispatch |
| `store_evidence` | Reservado | Redundante para folder-loader (persistência inline) |
| `extract_text` | Legado | Absorvido por `run_extractor { kind: primary }` (handler pdf) |
| `run_ocr` | Legado | Absorvido por `run_extractor { kind: ocr }` |

---

## Ciclo de vida de um job

Fluxo no SurrealBus (backend usado em testes E2E):

```mermaid
stateDiagram-v2
    [*] --> Queued: enqueue_job
    Queued --> Running: claim_next_job_for_topics
    Running --> Completed: complete_job
    Running --> Skipped: skip_job
    Running --> Retrying: fail_job (retryable)
    Running --> Dead: dead_job (fatal / max attempts)
    Retrying --> Running: available_at elapsed
    Retrying --> Dead: max attempts exceeded
```

| Transição | Função | Arquivo |
|-----------|--------|---------|
| Enqueue | `jobs::enqueue_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Claim (single topic) | `jobs::claim_next_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Claim (cross-topic) | `jobs::claim_next_job_for_topics` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Complete | `jobs::complete_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Skip | `jobs::skip_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Retry | `jobs::fail_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Dead | `jobs::dead_job` | [`jobs.rs`](../crates/meada-db/src/jobs.rs) |
| Poll loop | `DbJobRuntime` | [`db_workers.rs`](../crates/meada-bus/src/db_workers.rs) |

Leases expirados são recuperados em background via `recover_expired_leases`, devolvendo jobs `Running` para `Retrying`.

### Claim cross-topic

O `DbJobRuntime` (usado por `SurrealBus` e `MemoryBus` com DB) mantém um pool global de workers. Cada worker chama `claim_next_job_for_topics` com a lista de topics registrados e claima o job **mais antigo** (`ORDER BY created_at ASC`) entre eles — uma query atômica por iteração, em vez de round-robin por topic.

### Regra principal

> Iggy entrega oportunidade de execução. SurrealDB decide se o job pode executar.

No SurrealBus, publish e claim usam a mesma tabela `job`. No Iggy puro, o transporte é separado do estado — o worker precisa fazer claim no SurrealDB antes de processar.

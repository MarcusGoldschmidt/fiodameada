# Grafo de jobs

Este documento responde à pergunta **"quais jobs ativam quais jobs"**. Para o fluxo de dados e conceitos gerais, veja [pipeline.md](pipeline.md).

---

## Jobs implementados hoje

Apenas **2 tipos de job** existem de fato, com consumers registrados no worker.

### Diagrama

```mermaid
flowchart TD
    Trigger["Trigger externo\n(bus.publish)"] -->|"1x"| StartRun["start_loader_run"]
    StartRun -->|"1x root"| LoadPage["load_pagination"]
    LoadPage -->|"Nx filhos"| LoadPage
    LoadPage -->|"inline"| Persist["persist_items\n→ evidence + blob"]
    LoadPage -->|"inline"| Dispatch["dispatch_evidence"]
    Dispatch --> RunExt["run_extractor"]
    RunExt -->|"evidências derivadas"| PersistDerived["persist_derived_evidences"]
    PersistDerived --> Dispatch
    LoadPage -->|"quando active_paginations = 0"| CompleteRun["complete_loader_run\n(estado DB, sem job)"]
```

### Tabela de ativação

| Job | Topic | Ativado por | Ativa | Handler |
|-----|-------|-------------|-------|---------|
| `start_loader_run` | `start_loader_run` | publish externo (CLI/teste) | 1× `load_pagination` (root) | `handle_start_loader_run` |
| `load_pagination` | `load_pagination` | `start_loader_run` ou outro `load_pagination` | N× `load_pagination` (páginas filhas) | `handle_load_pagination` |

### Detalhes importantes

**`persist_items` enfileira `dispatch_evidence`.** Evidências derivadas de extractors também disparam dispatch após `persist_derived_evidences`.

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

**Apenas 2 consumers registrados** em [`context.rs`](../crates/meada-worker/src/context.rs): `StartLoaderRunConsumer` e `LoadPaginationConsumer`.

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
5. load_pagination (DIR:*)  → persist_items → evidence (pasta, size=0)
6. Quando todas as paginações completam → complete_loader_run
```

---

## Jobs planejados

Os payloads abaixo estão definidos (ou propostos) em [`job_payloads/mod.rs`](../crates/meada-core/src/models/job_payloads/mod.rs), mas **não há workers implementados** para a maioria deles.

### `dispatch_evidence`

**1 job por evidência criada.** Responsabilidade única — não executa extractors:

1. Validar tipo de arquivo — `mime_type` já resolvido em `persist_items` (sniff do blob na coleta; metadata do loader como fallback)
2. Consultar registry de extractors compatíveis
3. Enfileirar um `run_extractor` por extractor elegível

Payload proposto (ainda não existe em `meada-core`):

```rust
pub struct DispatchEvidencePayload {
    pub case_id: String,
    pub evidence_id: String,
    pub parent_evidence_id: Option<String>,
}

pub struct RunExtractorPayload {
    pub case_id: String,
    pub evidence_id: String,
    pub extractor_kind: ExtractorKind, // ex: ExtractorKind::Metadata
}
```

**Gatilho:** `persist_items` enfileira `dispatch_evidence` após cada `create_evidence` bem-sucedido.

#### Comportamento esperado

| Entrada | Ação |
|---------|------|
| Evidence com mime válido + extractors compatíveis | Enfileira N× `run_extractor` |
| Evidence sem mime / tipo desconhecido | Job skipped; nenhum extractor enfileirado |
| Evidence com mime válido mas sem extractors | Completa job sem fan-out |
| Blob ausente ou corrupto | Retryable ou fatal conforme `RuntimeError` |

#### Exemplos

```
Evidence (application/pdf)
  └─► dispatch_evidence
        ├─► run_extractor { kind: "metadata" }
        └─► run_extractor { kind: "extract-text" }   (quando existir)

Evidence (inode/directory, size=0)
  └─► dispatch_evidence → skipped (sem blob, sem extractors)

Evidence (text/plain)
  └─► dispatch_evidence
        └─► run_extractor { kind: "extract-text" }
```

**Registry de extractors:** cada plugin declara mime types suportados; o `dispatch_evidence` usa sniff do blob + registry para rotear. Extractors não validam MIME — apenas processam o conteúdo do blob.

### Diagrama da visão alvo

```mermaid
flowchart TD
    StartRun["start_loader_run"] --> LoadPage["load_pagination"]
    LoadPage --> LoadPage
    LoadPage -->|"1x por evidence"| Dispatch["dispatch_evidence"]
    Fetch["fetch_evidence"] --> Dispatch
    Dispatch -->|"valida mime + registry"| RunExt1["run_extractor\nmetadata"]
    Dispatch --> RunExt2["run_extractor\nextract-text"]
    Dispatch --> RunExt3["run_extractor\nocr"]
    RunExt1 --> Artifacts["artifacts no DB"]
    RunExt2 --> Artifacts
    RunExt3 --> Artifacts
    Artifacts --> ExtractEntities["extract_entities"]
    ExtractEntities --> ExtractRelations["extract_relations"]
    ExtractRelations --> UpdateGraph["update_graph"]
```

### Tabela de ativação (planejado)

| Job | Ativado por | Ativa |
|-----|-------------|-------|
| `dispatch_evidence` | `persist_items` (1× por evidence) ou `fetch_evidence` | 0–N× `run_extractor` |
| `run_extractor` | `dispatch_evidence` | `persist_artifacts`; evidências derivadas → `dispatch_evidence`; artefatos indexáveis → `index_embeddings` + `extract_entities` |
| `index_embeddings` | `persist_items` (text/plain), `persist_derived_evidences`, `persist_artifacts` | chunks no DB (+ embeddings) |
| `fetch_evidence` | loader HTTP/API | `dispatch_evidence` |
| `extract_entities` | `persist_artifacts` (artefato indexável) | `extract_relations` |
| `extract_relations` | `extract_entities` | relação sugerida no DB |
| `update_graph` | `extract_relations` | — (atualiza grafo no DB) |

### Evolução dos payloads existentes

| Job kind | Status | Papel na nova arquitetura |
|----------|--------|---------------------------|
| `dispatch_evidence` | **Novo** | Roteador: valida tipo → enfileira extractors |
| `run_extractor` | **Novo (genérico)** | Executa um extractor específico sobre uma evidence |
| `fetch_evidence` | Payload existe | Loaders HTTP/API: busca remota → evidence |
| `store_evidence` | Payload existe | Reservado para loaders que não persistem inline; redundante para folder-loader |
| `extract_text` | Payload existe | Absorvido por `run_extractor { kind: "extract-text" }` |
| `run_ocr` | Payload legado | Absorvido por `run_extractor { kind: "ocr" }` |
| `extract_entities` | Payload existe | Fase pós-extração, ativado por artefatos |
| `extract_relations` | Payload existe | Ativado por artefatos ou LLM |
| `update_graph` | Payload existe | Atualiza grafo no DB |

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

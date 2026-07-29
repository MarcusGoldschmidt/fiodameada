# Fio da Meada

**Fio da Meada** é um projeto open source para coleta, processamento e análise de evidências a partir de diferentes fontes de dados. O objetivo é permitir que documentos, páginas, imagens, PDFs, planilhas, APIs e outros tipos de dados sejam carregados por meio de loaders extensíveis, processados automaticamente e transformados em entidades, relações e grafos.

O projeto é pensado para rodar de forma embarcada, com poucas dependências externas, priorizando execução local, alta concorrência e extensibilidade.

## Objetivo

O sistema deve permitir:

* carregar dados de múltiplas fontes;
* baixar e armazenar evidências brutas;
* processar PDFs, imagens, HTML, planilhas e APIs;
* executar OCR quando necessário;
* extrair entidades como pessoas, empresas, documentos, contratos, valores, datas e eventos;
* usar LLMs para sugerir relações entre entidades;
* montar um grafo de relações com evidências rastreáveis;
* manter histórico, estado dos jobs, tentativas, erros e reprocessamento;
* permitir criação de novos loaders e processadores por plugins ou módulos.

## Arquitetura base

A stack principal do projeto:

* **Rust** como linguagem principal;
* **Tokio** como runtime assíncrono;
* **SurrealDB embedded** como banco de dados, grafo e storage de metadados;
* **Iggy** como mensageria/log de jobs;
* **storage local** para arquivos grandes, como PDFs, imagens, OCR e textos extraídos;
* **workers internos** para execução concorrente;
* **runtime próprio de jobs** para controle de estado, retry, backoff e recuperação.

Documentação da pipeline: [docs/pipeline.md](docs/pipeline.md).

## Papel de cada componente

### SurrealDB

O SurrealDB é a fonte de verdade do sistema.

Ele armazena:

* fontes configuradas;
* loaders;
* evidências;
* artefatos extraídos;
* jobs;
* entidades;
* menções;
* relações;
* status de revisão;
* auditoria;
* grafo de conexões.

### Iggy

O Iggy é usado como camada de mensageria.

Ele não armazena o estado completo dos jobs. O Iggy transporta mensagens pequenas contendo referências, como `job_id`, `kind` e metadados mínimos.

O estado real do job fica no SurrealDB.

Regra principal:

> Iggy entrega oportunidade de execução. SurrealDB decide se o job pode executar.

### Storage local

Arquivos grandes não devem ser salvos diretamente na mensageria.

O storage local armazenará:

* PDFs;
* imagens;
* HTML bruto;
* texto extraído;
* resultado de OCR;
* artefatos intermediários;
* arquivos baixados de loaders.

## Modelo de processamento

O fluxo geral é:

```txt
Loader
  -> descobre evidência
  -> dispatch_evidence -> run_extractor (primary + heavy extractors)
  -> artefatos / evidências derivadas
  -> index_embeddings (RAG)
  -> extract_entities -> extract_relations -> update_graph
```

Detalhes: [docs/pipeline.md](docs/pipeline.md) e [docs/jobs.md](docs/jobs.md).

## Tipos principais

### Job

```rust
pub struct Job<T> {
    pub id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub data: T,
}
```

O tipo `T` representa o payload tipado do job e deve ser serializável via Serde.

### MessageBus

O projeto terá uma abstração tipada de mensageria:

```rust
#[async_trait::async_trait]
pub trait MessageBus: Send + Sync {
    const KIND: &'static str;
    const TOPIC: &'static str;

    type Message: JobMessage;

    async fn consume(&self, msg: Job<Self::Message>) -> anyhow::Result<()>;

    async fn publish(&self, msg: Job<Self::Message>) -> anyhow::Result<()>;

    async fn publish_batch(&self, msgs: Vec<Job<Self::Message>>) -> anyhow::Result<()> {
        for msg in msgs {
            self.publish(msg).await?;
        }

        Ok(())
    }
}
```

### JobMessage

```rust
use serde::{de::DeserializeOwned, Serialize};

pub trait JobMessage:
    Serialize + DeserializeOwned + Send + Sync + 'static
{
}

impl<T> JobMessage for T
where
    T: Serialize + DeserializeOwned + Send + Sync + 'static,
{
}
```

## Exemplos de jobs

Jobs ativos na pipeline (consumers registrados):

* `start_loader_run` — inicia coleta de uma source
* `load_pagination` — paginação recursiva do loader
* `dispatch_evidence` — roteia MIME → extractors
* `run_extractor` — executa um extractor (primary, ocr, html, …)
* `index_embeddings` — chunking + embeddings (RAG)
* `extract_entities` / `extract_relations` / `update_graph` — GraphRAG

Payloads legados sem consumer: `fetch_evidence`, `store_evidence`, `extract_text`, `run_ocr`.

## Loaders

Loaders são módulos responsáveis por carregar dados de fontes externas.

Exemplos:

* loader HTTP;
* loader de filesystem;
* loader de CSV;
* loader de API;
* loader de sitemap;
* loader de RSS;
* loader com browser/headless;
* loader específico para uma fonte customizada.

O loader não decide a verdade do dado. Ele apenas coleta evidências.

## Evidências

Toda entrada relevante vira uma evidência.

Uma evidência pode ser:

* PDF;
* imagem;
* página HTML;
* arquivo local;
* planilha;
* resposta de API;
* documento textual;
* arquivo compactado.

Cada evidência deve ter:

* identificador;
* fonte;
* hash;
* caminho no storage;
* data de coleta;
* tipo;
* metadados;
* status de processamento.

## Artefatos

Artefatos são resultados extraídos das evidências.

Exemplos:

* texto de uma página;
* resultado de OCR;
* tabela extraída;
* metadados de PDF;
* links encontrados;
* imagens renderizadas;
* entidades detectadas;
* trechos de evidência.

## Entidades e relações

O sistema extrai entidades e monta relações entre elas via GraphRAG (LLM mock/ollama).

Exemplos de entidades:

* pessoa;
* empresa;
* organização;
* documento;
* contrato;
* evento;
* cargo;
* localização;
* processo;
* valor.

Exemplos de relações:

* pessoa associada a empresa;
* empresa relacionada a contrato;
* documento menciona entidade;
* entidade aparece em evidência;
* contrato possui valor;
* evento envolve pessoa;
* organização se relaciona com outra organização.

Toda relação deve ter evidência associada.

## LLM

A LLM é usada para sugerir relações, classificar documentos e interpretar trechos complexos.

A LLM não é fonte da verdade.

Ela deve retornar candidatos estruturados, sempre com:

* tipo da relação;
* entidades envolvidas;
* trecho de evidência;
* confiança;
* justificativa;
* referência ao documento ou artefato original.

## Runtime de jobs

O runtime do projeto controla:

* criação de jobs;
* publicação no Iggy;
* consumo concorrente;
* claim do job no SurrealDB;
* retries;
* backoff;
* jobs mortos;
* recuperação de jobs travados;
* reprocessamento;
* idempotência;
* encadeamento entre jobs.

## Estrutura do workspace

```txt
fiodameada/
├── crates/
│   ├── meada/              # Facade
│   ├── meada-core/         # Modelos, payloads, config
│   ├── meada-db/           # SurrealDB
│   ├── meada-bus/          # MessageBus (Memory / Iggy / Surreal)
│   ├── meada-storage/      # Blob storage
│   ├── meada-loader/       # Trait Loader
│   ├── meada-extractor/    # Trait Extractor
│   ├── meada-worker/       # Job consumers (pipeline)
│   ├── meada-cli/          # CLI — meada run
│   ├── meada-server/       # API HTTP + UI + MCP
│   ├── meada-api/          # Handlers da API
│   ├── meada-ai/           # RAG (chunking, embeddings, retrieve/ask)
│   ├── meada-graph/        # GraphRAG
│   ├── meada-mcp/          # MCP server
│   ├── meada-runtime/      # Runtime Deno/JS
│   ├── loaders/
│   │   ├── folder-loader/
│   │   └── runtime-loader/
│   └── extractors/
│       ├── primary-extractor/
│       ├── metadata-extractor/
│       ├── archive-extractor/
│       ├── pdf-extractor/
│       ├── regex-extractor/
│       ├── ocr-extractor/
│       ├── html-extractor/
│       ├── spreadsheet-extractor/
│       ├── office-extractor/
│       └── transcription-extractor/
│
├── web/                    # Frontend React
├── configs/                # Case YAML de exemplo
├── docs/                   # Documentação técnica
└── README.md
```

## Princípios do projeto

* O sistema deve ser embarcado primeiro.
* O usuário deve conseguir rodar com um comando.
* Loaders devem ser extensíveis.
* Jobs devem ser tipados.
* Evidências devem ser rastreáveis.
* Relações devem sempre apontar para evidências.
* Arquivos grandes ficam no storage, não na fila.
* SurrealDB é a fonte da verdade.
* Iggy é a camada de mensagens.
* O core não deve depender diretamente de uma implementação específica de transporte.
* O projeto deve ser simples de rodar localmente e preparado para crescer.

## Docker

Dependências de desenvolvimento (SurrealDB, Surrealist, Iggy) via Docker Compose. O CLI roda no host.

```bash
make docker-up
make run FOLDER=./data/emendas
```

Guia completo: [docs/docker.md](docs/docker.md).

## Web UI, server e desktop

O repositório inclui uma interface web em React 19 (Vite + Tailwind) e um servidor HTTP em Rust.

| Componente | Descrição |
|------------|-----------|
| `web/` | Frontend React — browse de cases/evidences + painel de status do pipeline |
| `meada-server` | API JSON read-only (`/api/v1/*`) + UI embutida (`web/dist`) |
| `meada-desktop` | App Tauri que embute o frontend e sobe `meada-server` como sidecar (`--api-only`) |

**Requisitos:** Node.js 20+ para o frontend.

### Desenvolvimento

```bash
# terminal 1 — API
make server-api DATA_DIR=fiodameada-db

# terminal 2 — frontend com proxy /api
make web-dev
```

Servidor standalone (API + UI embutida):

```bash
make server DATA_DIR=fiodameada-db
```

Desktop (Tauri):

```bash
make desktop-dev
```

O pipeline de ingestão roda no CLI (`make run` / `meada run --folder <path>`). **Por padrão**, o CLI sobe a web UI em `http://127.0.0.1:8787` junto com o monitor TUI — a UI observa o processamento em tempo real via `GET /api/v1/cases/{id}/status`. Use `--no-serve-ui` para desligar o servidor HTTP.

```bash
meada run --folder ./data              # TUI + web UI (default)
meada run --folder ./data --no-tui     # só web UI (headless)
meada run --folder ./data --no-serve-ui  # só TUI, sem HTTP
meada explore                          # TUI + web UI
meada explore --no-tui                 # só web UI
```

Para browse offline após um run, o binário standalone continua disponível:

```bash
make server DATA_DIR=fiodameada-db
```

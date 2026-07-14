# MCP Server

O `meada-server` expõe um servidor [Model Context Protocol](https://modelcontextprotocol.io/) via **Streamable HTTP** em `/mcp`. Clientes como Cursor e Claude Desktop podem investigar casos, monitorar o pipeline e usar RAG sobre evidências indexadas.

## Pré-requisitos

1. Pipeline executado — dados persistidos em `{data_dir}/db` e `{data_dir}/blobs`:

```bash
cargo run -p meada-cli -- run --folder /path/to/data
# ou: make run
```

2. Servidor HTTP ativo (porta padrão `8787`):

```bash
cargo run -p meada-server -- --data-dir fiodameada-db
# ou: make server-api
```

3. Para `ask_case` e `retrieve_chunks`: RAG habilitado no metadata do caso (`rag.enabled: true`). Ver [config.md](config.md) e [`configs/example.yaml`](../configs/example.yaml).

## Configuração no Cursor

Adicione ao MCP settings (`.cursor/mcp.json` ou configuração global):

```json
{
  "mcpServers": {
    "fiodameada": {
      "url": "http://127.0.0.1:8787/mcp"
    }
  }
}
```

O endpoint fica disponível automaticamente quando o `meada-server` sobe — inclusive durante `meada run` (UI em `:8787`) e no sidecar do `meada-desktop`.

## Tools disponíveis

| Tool | Quando usar |
|------|-------------|
| `list_cases` | Descobrir casos disponíveis |
| `get_case` | Metadados de um caso (inclui config RAG) |
| `get_case_status` | Verificar se pipeline/indexação terminou |
| `list_sources` | Fontes de dados do caso |
| `get_source` | Detalhe de uma fonte |
| `list_evidences` | Navegar inventário de evidências |
| `get_evidence` | Proveniência: artefatos, jobs, filhos |
| `list_artifacts` | Artefatos extraídos por caso/evidência |
| `get_artifact` | Detalhe de um artefato |
| `list_jobs` | Debug de jobs do pipeline |
| `get_job` | Payload e eventos de um job |
| `search_evidences` | Busca full-text em evidências (metadados/snippets) |
| `retrieve_chunks` | Busca RAG em chunks indexados |
| `ask_case` | Pergunta com resposta e citações (RAG + LLM) |

## Arquitetura

```
MCP Client → POST /mcp → rmcp StreamableHttpService → meada-mcp → meada-api → SurrealDB
```

Implementação:

- [`crates/meada-mcp/`](../crates/meada-mcp/) — handler MCP e tools
- [`crates/meada-server/src/routes/mcp.rs`](../crates/meada-server/src/routes/mcp.rs) — wiring HTTP

## Testes

```bash
cargo test -p meada-mcp --lib
cargo test -p meada-server --test mcp
```

## Fora de escopo (por enquanto)

- Transporte stdio (subprocesso)
- Resources URI (`meada://...`)
- Streaming de conteúdo de blobs via MCP
- Autenticação OAuth

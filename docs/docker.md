# Docker Compose

Dependências de desenvolvimento em containers: **ClickStack** (observabilidade), **SurrealDB**, **Surrealist**, **Iggy** e **Whisper/Speaches** (transcrição).

O `meada-cli` roda no host (`cargo` / `make`) — não há container da aplicação no compose.

## Subir dependências

```bash
cp .env.example .env
docker compose up -d
```

Verificar status:

```bash
docker compose ps
```

URLs:

| Serviço | URL |
|---------|-----|
| HyperDX (traces, logs, metrics) | http://localhost:8080 |
| OTLP HTTP | http://localhost:4318 |
| OTLP gRPC | localhost:4317 |
| Surrealist | http://localhost:3080 |
| SurrealDB | ws://localhost:8000 |
| Iggy Web UI | http://localhost:3010 |
| Iggy TCP | localhost:5100 |
| Whisper / Speaches API | http://localhost:8001/v1 |

No Surrealist, conecte com endpoint `ws://localhost:8000` e as credenciais do `.env` (`root` / `meada` por padrão).

## Whisper / Speaches (transcrição)

Serviço opcional para o extractor `transcription`. A porta **8001** evita conflito com o SurrealDB (`8000`).

```bash
docker compose up -d whisper
```

Habilite no metadata do case:

```json
{
  "extractors": {
    "transcription": {
      "enabled": true,
      "base_url": "http://localhost:8001/v1",
      "model": "Systran/faster-whisper-small",
      "language": "pt"
    }
  }
}
```

Na primeira transcrição, o modelo é baixado para o volume Docker `whisper-cache` (mapeado em `./data/whisper` no host, se preferir bind mount local).

## Observabilidade (OpenTelemetry)

O compose inclui **ClickStack** (`clickhouse/clickstack-local`) com HyperDX, ClickHouse e OTel Collector.

Telemetria do meada (traces, metrics, logs) é exportada via OTLP somente quando um endpoint está configurado (por exemplo `OTEL_EXPORTER_OTLP_ENDPOINT` no `.env`). Sem endpoint, o export fica desligado e não há tentativas de conexão com `localhost:4318`.

```bash
cp .env.example .env
docker compose up -d
make run FOLDER=./data/emendas DATA_DIR=fiodameada-db
```

Abra http://localhost:8080 para explorar traces do pipeline (`load_pagination`, `run_extractor`, etc.), logs estruturados e métricas (`meada.jobs.processed`, `meada.extractor.runs`).

Para desligar o export sem recompilar (mesmo com endpoint no `.env`):

```bash
export OTEL_SDK_DISABLED=true
```

Parar:

```bash
docker compose down
```

Ou via Makefile:

```bash
make docker-up
make docker-down
```

## Rodar o pipeline no host

Pré-requisitos no host:

- Rust (edition 2024)
- Node.js 20+ (para `make run`, que faz build da web UI)
- ExifTool (`brew install exiftool` no macOS, `apt install libimage-exiftool-perl` no Debian/Ubuntu)

```bash
# terminal 1 — dependências
make docker-up

# terminal 2 — pipeline (TUI + web UI)
make run FOLDER=./data/emendas DATA_DIR=fiodameada-db
```

Ou diretamente com cargo:

```bash
cargo run -p meada-cli -- run \
  --folder ./data/emendas \
  --data-dir fiodameada-db
```

Web UI do pipeline: http://127.0.0.1:8787

### YAML config com SurrealDB remoto

```bash
# database.kind: remote no configs/example.yaml (descomente a seção database)
cargo run -p meada-cli -- run --config configs/example.yaml
```

### Browse / explore após ingestão

```bash
make server DATA_DIR=fiodameada-db
```

```bash
cargo run -p meada-cli -- explore --data-dir fiodameada-db
# ou, com database no YAML:
cargo run -p meada-cli -- explore --config configs/example.yaml
```

## Limitações

1. **Dados do meada** ficam em `{data_dir}/db` no host (SurrealKV embutido) por padrão, **ou** em um servidor SurrealDB remoto quando `database.kind: remote` está no YAML do caso.
2. **Surrealist** conecta ao servidor SurrealDB standalone — com `database.kind: remote`, o meada usa o mesmo endpoint (`ws://localhost:8000`).
3. **Iggy** está disponível, mas o CLI ainda usa **SurrealBus** (fila no DB embutido). Integração futura exigiria flags/env no CLI.
4. **ExifTool** deve estar instalado no host para o metadata extractor.
5. A porta Iggy padrão no código (`8090`) difere da porta TCP exposta pelo compose (`5100`) — irrelevante hoje, pois o CLI não usa Iggy.

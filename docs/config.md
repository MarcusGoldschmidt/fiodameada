# Configuração de casos

Este documento descreve o arquivo YAML usado com `meada run --config` e a seção `extractors:` para habilitar/desabilitar extractors e ajustar suas opções.

## Visão geral

| Seção | Propósito |
|-------|-----------|
| `case` | Nome, descrição e metadados livres do caso |
| `sources` | Loaders (folder, runtime) e parâmetros de coleta |
| `extractors` | Extractors habilitados e configuração por plugin |

Exemplo mínimo: [`configs/example.yaml`](../configs/example.yaml).

```bash
meada run --config configs/example.yaml --data-dir ./fiodameada-db
```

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
```

### `primary`

Extractor unificado enfileirado por `dispatch_evidence`. Faz **um** `read_bytes` por evidência e executa handlers internos conforme o MIME (metadata, pdf, archive, regex). Processamentos pesados futuros (ex.: OCR) continuarão como extractors separados no dispatch.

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

## Roteamento MIME → extractors

O mapeamento está em [`registry.rs`](../crates/meada-worker/src/registry.rs) (`extractors_for_mime`). Quase todos os MIMEs enfileiram **`primary`**; a config filtra por `primary.enabled` e pelos handlers internos:

| MIME | Handlers do primary (se habilitados) |
|------|--------------------------------------|
| `application/pdf` | metadata, pdf (texto + imagens) |
| Arquivos compactados (zip, tar, …) | metadata, archive |
| Texto legível (`text/*`, json, xml, …) | metadata, regex |
| Demais (ex.: `image/jpeg`) | metadata |

Se `primary.enabled` for `false`, nenhum job de extração é enfileirado para aquela evidência.

## Tipos Rust

Definições em [`meada-core/src/config/extractors.rs`](../crates/meada-core/src/config/extractors.rs):

- `ExtractorsConfig`
- `MetadataExtractorConfig`, `ArchiveExtractorConfig`, `PdfExtractorConfig`, `RegexExtractorConfig`

Para criar novos extractors e registrá-los, veja [extractors.md](extractors.md).

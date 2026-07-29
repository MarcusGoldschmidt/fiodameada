# Como criar um extractor

Guia para implementar um plugin extractor no Fio da Meada: trait, registry, config e efeitos colaterais.

## O que é um extractor

Extractors **transformam** evidências existentes. Eles não coletam dados de fontes externas — isso é papel dos **loaders**.

Um extractor recebe uma evidência (com blob ou path), e pode produzir:

- **Artefatos** — JSON estruturado anexado à evidência (ex.: matches de regex)
- **Evidências derivadas** — novas evidências filhas com `parent_evidence_id`
- **Paginações** — continuação assíncrona (ex.: archive com muitas entradas)

Trait base: [`meada-extractor/src/extractor.rs`](../crates/meada-extractor/src/extractor.rs).

## Primary extractor

O [`primary-extractor`](../crates/extractors/primary-extractor/) é o extractor enfileirado por padrão em `dispatch_evidence`. Ele lê o blob **uma vez** e executa handlers internos conforme o MIME:

- `metadata` — ExifTool → artefato METADATA
- `pdf` — texto e imagens → evidências derivadas
- `archive` — entradas → evidências derivadas
- `regex` — padrões em texto legível → artefatos

Handlers pesados (OCR, HTML, planilhas, Office) ficam fora do primary e são enfileirados separadamente via `dispatch_evidence`.

### Skip de handlers em evidências derivadas

Use `DerivedEvidenceSpec.skip_primary_handlers` ao criar filhas sintéticas. O runtime persiste em `properties.primary_skip_handlers`. Ex.: texto extraído de PDF define `["metadata"]` para rodar só regex na filha.

IDs de handler: `metadata`, `archive`, `pdf_text`, `pdf_images`, `regex`.

## OCR extractor

O [`ocr-extractor`](../crates/extractors/ocr-extractor/) roda como job separado para evidências `image/*`. Usa backend pluggable (`OcrBackend`); o MVP implementa Tesseract atrás da feature `tesseract`.

Fluxo:

```
image/jpeg → dispatch → primary (metadata) + ocr
ocr → derivada text/plain → dispatch → primary (regex)
```

Config: `extractors.ocr` em [`config.md`](config.md). Imagens derivadas de PDF/archive ganham OCR automaticamente ao reentrar em `dispatch_evidence`.

## HTML extractor

O [`html-extractor`](../crates/extractors/html-extractor/) roda como job separado para evidências `text/html`. Emite artefato estruturado (`html:document`) e evidência derivada `text/plain` para regex/FTS.

Fluxo:

```
text/html → dispatch → primary (metadata) + html
html → derivada text/plain → dispatch → primary (regex)
```

## Spreadsheet extractor

O [`spreadsheet-extractor`](../crates/extractors/spreadsheet-extractor/) processa planilhas modernas (`xlsx`, `ods`, `csv`). Usa `calamine` para workbooks e `csv` para arquivos CSV. Emite artefato `spreadsheet:document` (abas e células) e evidência derivada `text/plain`.

Fluxo:

```
text/csv | xlsx | ods → dispatch → primary (metadata) + spreadsheet
spreadsheet → derivada text/plain → dispatch → primary (regex)
```

Arquivos OOXML/ODF compartilham magic bytes ZIP; a extensão tem prioridade sobre sniff para evitar roteamento incorreto ao handler `archive`.

## Office extractor

O [`office-extractor`](../crates/extractors/office-extractor/) processa documentos `docx` e `odt` via ZIP + XML (`quick-xml`). Emite artefato `office:document` (parágrafos) e evidência derivada `text/plain`.

Fluxo:

```
docx | odt → dispatch → primary (metadata) + office
office → derivada text/plain → dispatch → primary (regex)
```

## Transcription extractor

O [`transcription-extractor`](../crates/extractors/transcription-extractor/) roda como job separado para evidências `audio/*` e `video/*`. Usa API compatível com OpenAI Whisper (`POST /audio/transcriptions`); o MVP integra com [Speaches/Whisper via Docker](docker.md).

**Desabilitado por default** (`extractors.transcription.enabled: false`). Habilite explicitamente no metadata do case.

Fluxo:

```
audio/mpeg → dispatch → primary (metadata) + transcription
transcription → derivada text/plain → dispatch → primary (regex)
```

A filha `text/plain` define `primary_skip_handlers: ["metadata"]`, igual ao OCR e PDF.

## Passo a passo no código

### 1. Criar o crate

```
crates/extractors/<nome>-extractor/
├── Cargo.toml
└── src/
    └── lib.rs
```

Adicionar ao workspace em [`Cargo.toml`](../Cargo.toml) e como dependência de [`meada-worker/Cargo.toml`](../crates/meada-worker/Cargo.toml).

### 2. Implementar `Extractor`

```rust
#[async_trait::async_trait]
impl Extractor for MeuExtractor {
    fn kind(&self) -> &'static str {
        "meu-extractor"   // identificador estável
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        // ler blob: resolve_content_source + read_bytes
        // session.add_artifact_value(...) ou session.add_evidence(...)
        Ok(())
    }
}
```

Use `ExtractorError::Skipped` quando o tipo de arquivo não se aplica. Use `Retryable` para falhas transitórias (I/O).

Referências:

- [`metadata-extractor`](../crates/extractors/metadata-extractor/src/lib.rs) — artefato único
- [`regex-extractor`](../crates/extractors/regex-extractor/src/lib.rs) — múltiplos artefatos
- [`pdf-extractor`](../crates/extractors/pdf-extractor/src/lib.rs) — evidências derivadas
- [`ocr-extractor`](../crates/extractors/ocr-extractor/src/lib.rs) — OCR → evidência derivada text/plain
- [`html-extractor`](../crates/extractors/html-extractor/src/lib.rs) — parse HTML → text/plain + artefato estruturado
- [`spreadsheet-extractor`](../crates/extractors/spreadsheet-extractor/src/lib.rs) — planilhas → text/plain + artefato estruturado
- [`office-extractor`](../crates/extractors/office-extractor/src/lib.rs) — docx/odt → text/plain + artefato estruturado
- [`transcription-extractor`](../crates/extractors/transcription-extractor/src/lib.rs) — áudio/vídeo → text/plain
- [`archive-extractor`](../crates/extractors/archive-extractor/src/lib.rs) — muitas evidências derivadas + limites

### 3. Adicionar `ExtractorKind`

Em [`meada-core/src/models/extractor_kind.rs`](../crates/meada-core/src/models/extractor_kind.rs):

```rust
pub enum ExtractorKind {
    // ...
    MeuExtractor,
}
```

Implemente `as_str()` e serde (`rename_all = "kebab-case"`).

### 4. Registrar no worker

**Resolver** — [`meada-worker/src/registry.rs`](../crates/meada-worker/src/registry.rs):

```rust
ExtractorKind::MeuExtractor => Ok(Box::new(MeuExtractor::new(storage, config.meu.clone()))),
```

**Roteamento MIME** — mesma função, em `candidate_extractors_for_mime`:

```rust
if mime == "application/x-meu-tipo" {
    return &[ExtractorKind::MeuExtractor];
}
```

**Filtro por config** — `extractors_for_mime` já filtra por `config.is_enabled(kind)`; basta adicionar o variant em `ExtractorsConfig::is_enabled`.

### 5. Adicionar config

Em [`meada-core/src/config/extractors.rs`](../crates/meada-core/src/config/extractors.rs):

```rust
pub struct ExtractorsConfig {
    // ...
    #[serde(default)]
    pub meu: MeuExtractorConfig,
}

pub struct MeuExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    // campos específicos...
}
```

Documente os campos em [`docs/config.md`](config.md). A seção `extractors:` do case YAML é parseada automaticamente via `ExtractorsConfig` em [`case_file.rs`](../crates/meada-cli/src/case_file.rs).

## Efeitos colaterais

```mermaid
flowchart TD
    Extract["extractor.extract()"] --> Artifacts["session.add_artifact → tabela artifacts"]
    Extract --> Derived["session.add_evidence → evidence filha + blob"]
    Derived --> Persist["persist_derived_evidences"]
    Persist --> Dispatch["enqueue_dispatch_evidence"]
    Dispatch --> MoreExtractors["run_extractor para MIME da filha"]
    Persist -->|"text MIME"| IndexEmb["enqueue_index_embeddings"]
    Artifacts --> PersistArt["persist_artifacts"]
    PersistArt -->|"html/office/spreadsheet"| IndexEmb
    IndexEmb -->|"artifact chunks + graph.enabled"| GraphRAG["extract_entities → …"]
    Extract --> Pagination["session.enqueue_pagination → job run_extractor"]
```

Artefatos regex em evidências filhas entram na indexação quando `index_embeddings` roda na evidência pai: o worker carrega artefatos da **árvore** (raiz + descendentes via `parent_evidence_id`).

### Artefatos

`session.add_artifact_value(spec)` acumula artefatos na sessão. Após `extract()`, o worker chama `persist_artifacts` — registros na tabela `artifacts` ligados à evidência de origem.

### Evidências derivadas

`session.add_evidence(spec, bytes)` cria specs de filhas. O worker:

1. Persiste com `parent_evidence_id` apontando para a evidência processada
2. Enfileira `dispatch_evidence` para cada filha nova
3. Filhas passam pelo mesmo roteamento MIME → extractors (recursivo)

Ex.: PDF → texto derivado → regex encontra CPF no texto.

### Paginação

Extractors com trabalho multi-página chamam `session.enqueue_pagination(...)`. O worker enfileira outro `run_extractor` com a paginação indicada. Archive usa esse padrão internamente via extração em lote.

### Idempotência

Tabela `extractor_runs` tem índice único em `(case_id, evidence_id, extractor_kind)`. Re-dispatch do mesmo par não cria runs duplicados.

### Erros

| Variante | Efeito |
|----------|--------|
| `Skipped` | Run marcado como skipped; sem retry |
| `Retryable` | Job reenfileirado até `max_attempts` |
| `Fatal` | Run falha; job pode ir para dead |

## Onde configurar

| Camada | O quê |
|--------|-------|
| Case YAML `extractors.<nome>` | enable/disable e opções por extractor |
| `ExtractorsConfig::default()` | Defaults quando metadata não tem `extractors` |
| `case.metadata.extractors` | Persistido no DB na criação do caso |

Detalhes: [config.md](config.md).

## Testes

### Unitário (plugin)

Use `meada_extractor::testing::MockSession`:

```rust
let mut session = MockSession::new(pagination, evidence.clone(), inline_threshold);
extractor.extract(&mut session, evidence, pagination).await?;
let result = session.into_result();
assert!(!result.artifacts.is_empty());
```

Exemplos: [`regex-extractor/tests/`](../crates/extractors/regex-extractor/tests/), [`pdf-extractor/tests/`](../crates/extractors/pdf-extractor/tests/).

### Integração (worker)

Monte `MeadaConfig` in-memory, registre workers, crie case com `metadata.extractors`, publique `DispatchEvidenceMessage` e verifique `extractor_runs` / artefatos.

Exemplos:

- [`extractors_config_worker.rs`](../crates/meada-worker/tests/extractors_config_worker.rs) — extractors desabilitados
- [`pdf_regex_extractor_worker.rs`](../crates/meada-worker/tests/pdf_regex_extractor_worker.rs) — pipeline PDF → regex

## Checklist

- [ ] Crate em `crates/extractors/`
- [ ] `impl Extractor` com `kind()` estável
- [ ] `ExtractorKind` + `resolve_extractor` + `candidate_extractors_for_mime`
- [ ] `MeuExtractorConfig` em `ExtractorsConfig` + `is_enabled`
- [ ] Entrada em `docs/config.md`
- [ ] Testes unitários no crate; E2E no worker se aplicável

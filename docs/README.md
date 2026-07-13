# Documentação — Fio da Meada

Documentação técnica do projeto.

## Índice

| Documento | Descrição |
|-----------|-----------|
| [pipeline.md](pipeline.md) | Visão geral da pipeline de dados (coleta, dispatch, extração, grafo) |
| [jobs.md](jobs.md) | Grafo detalhado de jobs — quais jobs ativam quais jobs |
| [config.md](config.md) | Case YAML e configuração de extractors |
| [extractors.md](extractors.md) | Como criar um extractor plugin no código |
| [Schema SurrealDB](../crates/meada-db/database/schema/README.md) | Mapeamento Rust ↔ tabelas SurrealQL |

## Leitura recomendada

1. [README.md](../README.md) — visão e princípios do projeto
2. [pipeline.md](pipeline.md) — entender o fluxo de dados
3. [config.md](config.md) — configurar casos e extractors
4. [jobs.md](jobs.md) — entender a orquestração por jobs
5. [extractors.md](extractors.md) — estender a pipeline com novos extractors

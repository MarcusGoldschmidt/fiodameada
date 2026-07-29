# Schema SurrealQL

Each `.surql` file defines one table. Rust models live in `meada-core/src/models/` with a 1:1 mapping:

| Rust model | Schema file | Table |
|------------|-------------|-------|
| `Case` | `cases.surql` | `case` |
| `Source` | `sources.surql` | `source` |
| `LoaderRun` | `loader_runs.surql` | `loader_run` |
| `LoaderPagination` | `loader_paginations.surql` | `loader_pagination` |
| `ExtractorRun` | `extractor_runs.surql` | `extractor_run` |
| `Evidence` | `evidences.surql` | `evidence` (`parent_evidence_id`, `root_evidence_id`) |
| `Artifact` | `artifacts.surql` | `artifact` (`evidence_id`, `root_evidence_id`) |
| `Chunk` | `chunks.surql` | `chunk` |
| `Person` | `persons.surql` | `person` |
| `Company` | `companies.surql` | `company` |
| `Organization` | `organizations.surql` | `organization` |
| `Document` | `documents.surql` | `document` |
| `Event` | `events.surql` | `event` |
| `Role` | `roles.surql` | `role` |
| `Location` | `locations.surql` | `location` |
| `Value` | `values.surql` | `value` |
| `Mention` | `mentions.surql` | `mention` (`evidence_id`, `root_evidence_id`) |
| `Relation` | `relations.surql` | `relation` |
| `GraphCommunity` | `graph_communities.surql` | `graph_community` |
| `Job` | `jobs.surql` | `job` |
| `JobEvent` | `job_events.surql` | `job_event` |
| `SessionEventRecord` | `session_events.surql` | `session_event` |
| `ChatMessage` | `chat_messages.surql` | `chat_message` |
| `LlmCall` | `llm_calls.surql` | `llm_call` |

Schemas are embedded via `surrealkit::embed_schema!()` and synced on connect.

Enum values use PascalCase (`Queued`, `Running`, `Folder`, etc.) — no `rename_all`.

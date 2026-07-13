use meada::bus::SurrealBusConfig;
use meada::core::{CreateCaseInput, JobStatus};
use meada::{
    BusConfig, DbConfig, FnConsumer, MeadaConfig, Message, MessageBus, Packet, StorageConfig,
};
use meada_worker::record_id_to_string;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct FetchEvidence {
    case_id: String,
    url: String,
}

impl Message for FetchEvidence {
    fn topic() -> &'static str {
        "evidence.fetch"
    }
}

#[tokio::test]
async fn surreal_bus_end_to_end_via_facade() {
    let meada = MeadaConfig {
        db: DbConfig::memory(),
        bus: BusConfig::surreal(SurrealBusConfig {
            poll_interval: Duration::from_millis(10),
            ..Default::default()
        }),
        storage: StorageConfig::Memory,
    }
    .build()
    .await
    .unwrap();

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "facade-e2e".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    meada
        .register_consumer(FnConsumer::new(move |packet: Packet<FetchEvidence>| {
            tx.send(packet.data.url).unwrap();
            Ok(())
        }))
        .await
        .unwrap();

    meada
        .bus
        .publish(FetchEvidence {
            case_id: record_id_to_string(&case.id),
            url: "https://example.com/doc.pdf".to_string(),
        })
        .await
        .unwrap();

    let url = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(url, "https://example.com/doc.pdf");

    // O estado do job fica consultável direto no DB, sem passar pelo bus.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let completed = meada::db::jobs::count_by_status(&meada.db, JobStatus::Completed)
            .await
            .unwrap();

        if completed == 1 {
            break;
        }

        assert!(
            tokio::time::Instant::now() < deadline,
            "job never reached completed status"
        );

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Storage segue funcionando no mesmo build.
    meada
        .storage
        .store("evidence/doc.pdf", b"pdf")
        .await
        .unwrap();
    assert!(meada.storage.exists("evidence/doc.pdf").await.unwrap());
}

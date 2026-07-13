use crate::message::{Message, Packet};
use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Formato de transporte compartilhado entre os backends do bus.
///
/// Publicar em um backend e consumir em outro produz o mesmo `Packet`,
/// pois todos serializam mensagens através deste envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Envelope {
    pub(crate) id: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) topic: String,
    pub(crate) payload: Vec<u8>,
    pub(crate) headers: HashMap<String, String>,
}

impl Envelope {
    pub(crate) fn from_msg<T: Message>(msg: T) -> anyhow::Result<Self> {
        let topic = T::topic().to_string();

        let payload = serde_json::to_vec(&msg)
            .with_context(|| format!("failed to serialize message for topic {topic}"))?;

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            created_at: Utc::now(),
            topic,
            payload,
            headers: HashMap::new(),
        })
    }

    pub(crate) fn into_packet<T: Message>(self) -> anyhow::Result<Packet<T>> {
        let data = serde_json::from_slice::<T>(&self.payload)
            .with_context(|| format!("failed to deserialize message from topic {}", self.topic))?;

        Ok(Packet {
            id: self.id,
            created_at: self.created_at,
            data,
            headers: self.headers,
        })
    }

    pub(crate) fn to_bytes(&self) -> anyhow::Result<Vec<u8>> {
        serde_json::to_vec(self)
            .with_context(|| format!("failed to serialize envelope for topic {}", self.topic))
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
        serde_json::from_slice(bytes).context("failed to deserialize envelope")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    struct TestMessage {
        value: String,
    }

    impl Message for TestMessage {
        fn topic() -> &'static str {
            "envelope.test"
        }
    }

    #[test]
    fn round_trips_message_through_bytes() {
        let envelope = Envelope::from_msg(TestMessage {
            value: "hello".to_string(),
        })
        .unwrap();

        assert_eq!(envelope.topic, TestMessage::topic());

        let bytes = envelope.to_bytes().unwrap();
        let decoded = Envelope::from_bytes(&bytes).unwrap();
        let packet = decoded.into_packet::<TestMessage>().unwrap();

        assert_eq!(packet.data.value, "hello");
        assert_eq!(packet.topic(), TestMessage::topic());
    }

    #[test]
    fn rejects_payload_of_wrong_shape() {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        struct OtherMessage {
            count: u64,
        }

        impl Message for OtherMessage {
            fn topic() -> &'static str {
                "envelope.other"
            }
        }

        let envelope = Envelope::from_msg(OtherMessage { count: 7 }).unwrap();

        assert!(envelope.into_packet::<TestMessage>().is_err());
    }
}

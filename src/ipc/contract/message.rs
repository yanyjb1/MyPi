// One frame on the wire: kind, name, payload. Requests and replies share the shape.

use std::io;
use std::sync::Arc;

use super::text::Text;
use serde::{Deserialize, Serialize};

// One line in either direction. `payload` is always an object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frame {
    pub kind: String,
    pub name: String,
    #[serde(default = "empty_object")]
    pub payload: serde_json::Value,
}

fn empty_object() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

impl Frame {
    pub fn new(kind: impl Into<String>, name: &str, payload: serde_json::Value) -> Frame {
        Frame {
            kind: kind.into(),
            name: name.to_string(),
            payload,
        }
    }

    // A reply to `request`: same kind, same name, new payload.
    pub fn reply_to(request: &Frame, payload: serde_json::Value) -> Frame {
        Frame::new(request.kind.clone(), &request.name, payload)
    }

    // An error frame answering `request`.
    pub fn error_to(request: &Frame, text: Text) -> Frame {
        Frame::reply_to(request, crate::ipc::contract::error::payload(text))
    }
}

// One outbound wire item: either a shared JSON-tree frame or a single-use streaming serializer.
pub enum Outgoing {
    Frame(Arc<Frame>),
    Stream(Box<dyn FnOnce(&mut dyn io::Write) -> io::Result<()> + Send>),
}

impl Outgoing {
    pub fn frame(frame: Frame) -> Self {
        Self::Frame(Arc::new(frame))
    }

    // Stream a single reply frame straight to the wire without building an intermediate `Value` tree or `Vec<u8>`.
    pub fn stream<P: Serialize + Send + 'static>(
        kind: impl Into<String>,
        name: impl Into<String>,
        payload: P,
    ) -> Self {
        #[derive(Serialize)]
        struct Wire<T> {
            kind: String,
            name: String,
            payload: T,
        }
        let wire = Wire {
            kind: kind.into(),
            name: name.into(),
            payload,
        };
        Self::Stream(Box::new(move |out| {
            serde_json::to_writer(&mut *out, &wire)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            out.write_all(b"\n")
        }))
    }

    // Serialize this item directly into `out` as one newline-terminated JSON line.
    pub fn write_to(self, out: &mut dyn io::Write) -> io::Result<()> {
        match self {
            Self::Frame(frame) => {
                serde_json::to_writer(&mut *out, frame.as_ref())
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                out.write_all(b"\n")
            }
            Self::Stream(writer) => writer(out),
        }
    }
}

// Versioned ACP protocol definitions shared by client and (future) server implementations.

pub mod v1;

// Negotiated ACP major protocol version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolVersion {
    V1 = 1,
    V2 = 2,
}

impl ProtocolVersion {
    pub fn as_u16(self) -> u16 {
        self as u16
    }

    pub fn from_u64(raw: u64) -> Option<Self> {
        match raw {
            1 => Some(Self::V1),
            2 => Some(Self::V2),
            _ => None,
        }
    }
}

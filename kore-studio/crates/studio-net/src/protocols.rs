//! Message serialization and frame handling protocols.

use crate::Result;
use bytes::Bytes;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: u32,
    pub msg_type: MessageType,
    pub payload: Vec<u8>,
    pub sequence: u32,
}

impl Message {
    pub fn new(id: u32, msg_type: MessageType, payload: Vec<u8>) -> Self {
        Message { id, msg_type, payload, sequence: 0 }
    }

    pub fn with_sequence(mut self, sequence: u32) -> Self {
        self.sequence = sequence;
        self
    }

    pub fn size(&self) -> usize {
        4 + 1 + self.payload.len() + 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MessageType {
    Data = 0,
    Control = 1,
    Heartbeat = 2,
    Ack = 3,
    Error = 4,
}

impl MessageType {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(MessageType::Data),
            1 => Some(MessageType::Control),
            2 => Some(MessageType::Heartbeat),
            3 => Some(MessageType::Ack),
            4 => Some(MessageType::Error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub header: FrameHeader,
    pub payload: Bytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub frame_type: u8,
    pub flags: u8,
    pub length: u32,
}

impl Frame {
    pub fn new(frame_type: u8, flags: u8, payload: Bytes) -> Self {
        let length = payload.len() as u32;
        Frame {
            header: FrameHeader { frame_type, flags, length },
            payload,
        }
    }

    pub fn total_size(&self) -> usize {
        9 + self.payload.len()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.total_size());
        bytes.push(self.header.frame_type);
        bytes.push(self.header.flags);
        bytes.extend_from_slice(&self.header.length.to_be_bytes());
        bytes.extend_from_slice(&self.payload);
        bytes
    }

    pub fn decode(data: &[u8]) -> Result<(Self, usize)> {
        if data.len() < 9 {
            return Err(crate::NetError::ProtocolError("insufficient data".into()));
        }
        let frame_type = data[0];
        let flags = data[1];
        let length = u32::from_be_bytes([data[2], data[3], data[4], data[5]]);
        let payload_start = 6;
        let payload_end = payload_start + length as usize;
        if data.len() < payload_end {
            return Err(crate::NetError::ProtocolError("incomplete payload".into()));
        }
        let payload = Bytes::copy_from_slice(&data[payload_start..payload_end]);
        let frame = Frame {
            header: FrameHeader { frame_type, flags, length },
            payload,
        };
        Ok((frame, payload_end))
    }
}

pub struct MessageCodec;

impl MessageCodec {
    pub fn encode(message: &Message) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&message.id.to_be_bytes());
        bytes.push(message.msg_type as u8);
        bytes.extend_from_slice(&(message.payload.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&message.sequence.to_be_bytes());
        bytes.extend_from_slice(&message.payload);
        bytes
    }

    pub fn decode(data: &[u8]) -> Result<(Message, usize)> {
        if data.len() < 13 {
            return Err(crate::NetError::ProtocolError("insufficient data".into()));
        }
        let id = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        let msg_type_byte = data[4];
        let msg_type = MessageType::from_u8(msg_type_byte)
            .ok_or_else(|| crate::NetError::ProtocolError("invalid type".into()))?;
        let payload_len = u32::from_be_bytes([data[5], data[6], data[7], data[8]]) as usize;
        let sequence = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
        let payload_start = 13;
        let payload_end = payload_start + payload_len;
        if data.len() < payload_end {
            return Err(crate::NetError::ProtocolError("incomplete payload".into()));
        }
        let payload = data[payload_start..payload_end].to_vec();
        let message = Message { id, msg_type, payload, sequence };
        Ok((message, payload_end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn m0() { let m = Message::new(1, MessageType::Data, vec![1, 2, 3]); assert_eq!(m.id, 1); assert_eq!(m.msg_type, MessageType::Data); }
    #[test] fn m1() { let m = Message::new(1, MessageType::Data, vec![]).with_sequence(42); assert_eq!(m.sequence, 42); }
    #[test] fn m2() { let m = Message::new(1, MessageType::Data, vec![1, 2, 3, 4, 5]); assert_eq!(m.size(), 14); }
    #[test] fn m3() { let m = Message::new(1, MessageType::Control, vec![]); assert_eq!(m.size(), 9); }
    #[test] fn mt0() { assert_eq!(MessageType::from_u8(0), Some(MessageType::Data)); }
    #[test] fn mt1() { assert_eq!(MessageType::from_u8(1), Some(MessageType::Control)); }
    #[test] fn mt2() { assert_eq!(MessageType::from_u8(2), Some(MessageType::Heartbeat)); }
    #[test] fn mt3() { assert_eq!(MessageType::from_u8(3), Some(MessageType::Ack)); }
    #[test] fn mt4() { assert_eq!(MessageType::from_u8(4), Some(MessageType::Error)); }
    #[test] fn mt5() { assert_eq!(MessageType::from_u8(255), None); }
    #[test] fn f0() { let p = Bytes::from_static(b"test"); let f = Frame::new(1, 0, p.clone()); assert_eq!(f.header.frame_type, 1); assert_eq!(f.header.length, 4); }
    #[test] fn f1() { let p = Bytes::from_static(b"hello"); let f = Frame::new(1, 0, p); assert_eq!(f.total_size(), 14); }
    #[test] fn f2() { let p = Bytes::from_static(b"test"); let f = Frame::new(1, 0, p); let e = f.encode(); assert_eq!(e[0], 1); assert_eq!(&e[6..], b"test"); }
    #[test] fn mc0() { let m = Message::new(42, MessageType::Data, vec![1, 2, 3]); let e = MessageCodec::encode(&m); assert_eq!(&e[0..4], &42u32.to_be_bytes()); assert_eq!(e[4], 0); }
    #[test] fn mc1() { let orig = Message::new(100, MessageType::Control, vec![10, 20, 30]).with_sequence(5); let e = MessageCodec::encode(&orig); let (dec, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(orig, dec); }
    #[test] fn mc2() { let r = MessageCodec::decode(&[1, 2, 3]); assert!(r.is_err()); }
    #[test] fn mc3() { let mut d = vec![0; 13]; d[5] = 100; let r = MessageCodec::decode(&d); assert!(r.is_err()); }
    #[test] fn mc4() { let mut d = vec![0; 20]; d[4] = 255; let r = MessageCodec::decode(&d); assert!(r.is_err()); }
    #[test] fn mc5() { for t in &[MessageType::Data, MessageType::Control, MessageType::Heartbeat, MessageType::Ack, MessageType::Error] { let m = Message::new(1, *t, vec![42]); let e = MessageCodec::encode(&m); let (d, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(d.msg_type, *t); } }
    #[test] fn mc6() { let lp = vec![255u8; 10000]; let m = Message::new(1, MessageType::Data, lp.clone()); let e = MessageCodec::encode(&m); let (d, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(d.payload, lp); }
    #[test] fn fd0() { let p = Bytes::from_static(b"frame payload"); let f = Frame::new(5, 2, p.clone()); let e = f.encode(); let (d, _) = Frame::decode(&e).unwrap(); assert_eq!(d.header.frame_type, 5); assert_eq!(d.payload, p); }
    #[test] fn fm0() { for i in 0..5 { let f = Frame::new(i, 0, Bytes::from(format!("frame {}", i))); let e = f.encode(); let (d, _) = Frame::decode(&e).unwrap(); assert_eq!(d.header.frame_type, f.header.frame_type); } }
    #[test] fn ms0() { let m = Message::new(1, MessageType::Data, vec![]).with_sequence(1000); let e = MessageCodec::encode(&m); let (d, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(d.sequence, 1000); }
    #[test] fn ms1() { let m = Message::new(1, MessageType::Data, vec![]); let e = MessageCodec::encode(&m); let (d, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(d.sequence, 0); }
    #[test] fn fz0() { let f = Frame::new(1, 0, Bytes::new()); let e = f.encode(); let (d, _) = Frame::decode(&e).unwrap(); assert_eq!(d.payload.len(), 0); }
    #[test] fn mi0() { let m = Message::new(u32::MAX, MessageType::Data, vec![]); let e = MessageCodec::encode(&m); let (d, _) = MessageCodec::decode(&e).unwrap(); assert_eq!(d.id, u32::MAX); }
}

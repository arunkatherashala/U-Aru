//! Message serialization and frame handling protocols.

use crate::Result;
use bytes::{Bytes, BytesMut};
use serde::{Deserialize, Serialize};

/// A network message with metadata.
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

/// Message type enumeration.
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

/// A frame in the protocol.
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
            return Err(crate::NetError::ProtocolError("insufficient data for frame header".into()));
        }

        let frame_type = data[0];
        let flags = data[1];
        let length = u32::from_be_bytes([data[2], data[3], data[4], data[5]]);
        let checksum = u32::from_be_bytes([data[6], data[7], data[8], data[9]]);

        let payload_start = 10;
        let payload_end = payload_start + length as usize;

        if data.len() < payload_end {
            return Err(crate::NetError::ProtocolError("incomplete frame payload".into()));
        }

        let payload = Bytes::copy_from_slice(&data[payload_start..payload_end]);
        let frame = Frame {
            header: FrameHeader { frame_type, flags, length },
            payload,
        };

        Ok((frame, payload_end))
    }
}

/// Message codec for serialization/deserialization.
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
            return Err(crate::NetError::ProtocolError("insufficient data for message".into()));
        }

        let id = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        let msg_type_byte = data[4];
        let msg_type = MessageType::from_u8(msg_type_byte)
            .ok_or_else(|| crate::NetError::ProtocolError("invalid message type".into()))?;
        let payload_len = u32::from_be_bytes([data[5], data[6], data[7], data[8]]) as usize;
        let sequence = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);

        let payload_start = 13;
        let payload_end = payload_start + payload_len;

        if data.len() < payload_end {
            return Err(crate::NetError::ProtocolError("incomplete message payload".into()));
        }

        let payload = data[payload_start..payload_end].to_vec();
        let message = Message { id, msg_type, payload, sequence };

        Ok((message, payload_end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_creation() {
        let msg = Message::new(1, MessageType::Data, vec![1, 2, 3]);
        assert_eq!(msg.id, 1);
        assert_eq!(msg.msg_type, MessageType::Data);
        assert_eq!(msg.payload, vec![1, 2, 3]);
        assert_eq!(msg.sequence, 0);
    }

    #[test]
    fn message_with_sequence() {
        let msg = Message::new(1, MessageType::Data, vec![]).with_sequence(42);
        assert_eq!(msg.sequence, 42);
    }

    #[test]
    fn message_size_calculation() {
        let msg = Message::new(1, MessageType::Data, vec![1, 2, 3, 4, 5]);
        assert_eq!(msg.size(), 14); // 4 + 1 + 5 + 4
    }

    #[test]
    fn message_size_empty_payload() {
        let msg = Message::new(1, MessageType::Control, vec![]);
        assert_eq!(msg.size(), 9); // 4 + 1 + 0 + 4
    }

    #[test]
    fn message_type_from_u8_data() {
        assert_eq!(MessageType::from_u8(0), Some(MessageType::Data));
    }

    #[test]
    fn message_type_from_u8_control() {
        assert_eq!(MessageType::from_u8(1), Some(MessageType::Control));
    }

    #[test]
    fn message_type_from_u8_heartbeat() {
        assert_eq!(MessageType::from_u8(2), Some(MessageType::Heartbeat));
    }

    #[test]
    fn message_type_from_u8_ack() {
        assert_eq!(MessageType::from_u8(3), Some(MessageType::Ack));
    }

    #[test]
    fn message_type_from_u8_error() {
        assert_eq!(MessageType::from_u8(4), Some(MessageType::Error));
    }

    #[test]
    fn message_type_from_u8_invalid() {
        assert_eq!(MessageType::from_u8(255), None);
    }

    #[test]
    fn frame_creation() {
        let payload = Bytes::from_static(b"test");
        let frame = Frame::new(1, 0, payload.clone());
        assert_eq!(frame.header.frame_type, 1);
        assert_eq!(frame.header.flags, 0);
        assert_eq!(frame.header.length, 4);
        assert_eq!(frame.payload, payload);
    }

    #[test]
    fn frame_total_size() {
        let payload = Bytes::from_static(b"hello");
        let frame = Frame::new(1, 0, payload);
        assert_eq!(frame.total_size(), 14); // 9 + 5
    }

    #[test]
    fn frame_encode() {
        let payload = Bytes::from_static(b"test");
        let frame = Frame::new(1, 0, payload);
        let encoded = frame.encode();

        assert_eq!(encoded[0], 1); // frame_type
        assert_eq!(encoded[1], 0); // flags
        assert_eq!(u32::from_be_bytes([encoded[2], encoded[3], encoded[4], encoded[5]]), 4);
        assert_eq!(&encoded[9..], b"test");
    }

    #[test]
    fn message_codec_encode() {
        let msg = Message::new(42, MessageType::Data, vec![1, 2, 3]);
        let encoded = MessageCodec::encode(&msg);

        assert_eq!(&encoded[0..4], &42u32.to_be_bytes());
        assert_eq!(encoded[4], 0); // Data type
        assert_eq!(u32::from_be_bytes([encoded[5], encoded[6], encoded[7], encoded[8]]), 3);
        assert_eq!(&encoded[13..], &[1, 2, 3]);
    }

    #[test]
    fn message_codec_encode_decode_roundtrip() {
        let original = Message::new(100, MessageType::Control, vec![10, 20, 30]).with_sequence(5);
        let encoded = MessageCodec::encode(&original);
        let (decoded, _) = MessageCodec::decode(&encoded).unwrap();

        assert_eq!(original, decoded);
    }

    #[test]
    fn message_codec_decode_error_insufficient_data() {
        let result = MessageCodec::decode(&[1, 2, 3]);
        assert!(result.is_err());
    }

    #[test]
    fn message_codec_decode_error_incomplete_payload() {
        let mut data = vec![0; 13];
        data[5] = 100; // set payload length to 100
        let result = MessageCodec::decode(&data);
        assert!(result.is_err());
    }

    #[test]
    fn message_codec_decode_error_invalid_type() {
        let mut data = vec![0; 20];
        data[4] = 255; // invalid message type
        let result = MessageCodec::decode(&data);
        assert!(result.is_err());
    }

    #[test]
    fn message_codec_all_types() {
        for msg_type in &[MessageType::Data, MessageType::Control, MessageType::Heartbeat,
                          MessageType::Ack, MessageType::Error] {
            let msg = Message::new(1, *msg_type, vec![42]);
            let encoded = MessageCodec::encode(&msg);
            let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
            assert_eq!(decoded.msg_type, *msg_type);
        }
    }

    #[test]
    fn message_codec_large_payload() {
        let large_payload = vec![255u8; 10000];
        let msg = Message::new(1, MessageType::Data, large_payload.clone());
        let encoded = MessageCodec::encode(&msg);
        let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
        assert_eq!(decoded.payload, large_payload);
    }

    #[test]
    fn frame_encode_decode() {
        let payload = Bytes::from_static(b"frame payload");
        let frame = Frame::new(5, 2, payload.clone());
        let encoded = frame.encode();
        let (decoded, _) = Frame::decode(&encoded).unwrap();

        assert_eq!(decoded.header.frame_type, 5);
        assert_eq!(decoded.header.flags, 2);
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn frame_encode_multiple_frames() {
        let frames: Vec<Frame> = (0..5)
            .map(|i| Frame::new(i, 0, Bytes::from(format!("frame {}", i))))
            .collect();

        for frame in frames {
            let encoded = frame.encode();
            let (decoded, _) = Frame::decode(&encoded).unwrap();
            assert_eq!(decoded.header.frame_type, frame.header.frame_type);
        }
    }

    #[test]
    fn message_codec_sequence_handling() {
        let msg = Message::new(1, MessageType::Data, vec![]).with_sequence(1000);
        let encoded = MessageCodec::encode(&msg);
        let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
        assert_eq!(decoded.sequence, 1000);
    }

    #[test]
    fn message_codec_zero_sequence() {
        let msg = Message::new(1, MessageType::Data, vec![]);
        let encoded = MessageCodec::encode(&msg);
        let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
        assert_eq!(decoded.sequence, 0);
    }

    #[test]
    fn frame_zero_length_payload() {
        let frame = Frame::new(1, 0, Bytes::new());
        let encoded = frame.encode();
        let (decoded, _) = Frame::decode(&encoded).unwrap();
        assert_eq!(decoded.payload.len(), 0);
    }

    #[test]
    fn message_codec_max_id() {
        let msg = Message::new(u32::MAX, MessageType::Data, vec![]);
        let encoded = MessageCodec::encode(&msg);
        let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
        assert_eq!(decoded.id, u32::MAX);
    }

    #[test]
    fn frame_max_length() {
        let large_payload = Bytes::from(vec![0u8; 65535]);
        let frame = Frame::new(1, 0, large_payload.clone());
        assert_eq!(frame.header.length, 65535);
    }

    #[test]
    fn message_multiple_roundtrips() {
        for i in 0..20 {
            let msg = Message::new(i, MessageType::Data, vec![i as u8; i as usize]);
            let encoded = MessageCodec::encode(&msg);
            let (decoded, _) = MessageCodec::decode(&encoded).unwrap();
            assert_eq!(decoded.id, i);
        }
    }
}

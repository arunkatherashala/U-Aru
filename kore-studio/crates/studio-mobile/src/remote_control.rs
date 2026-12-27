//! Remote control protocol for mobile devices.
//!
//! This module handles command execution and remote control of KORE Studio
//! from mobile devices.

use crate::{DeviceId, MobileError, MobileResult, SessionId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Command types that can be executed remotely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandType {
    Play,
    Pause,
    Stop,
    SeekTo(u32),
    SetVolume(u32),
    SelectNode(String),
    PlayAnimation(String),
    StopAnimation,
    RotateView(f32, f32),
    ZoomView(f32),
    Custom(String),
}

impl CommandType {
    /// Get a human-readable name for the command.
    pub fn name(&self) -> &str {
        match self {
            CommandType::Play => "play",
            CommandType::Pause => "pause",
            CommandType::Stop => "stop",
            CommandType::SeekTo(_) => "seek",
            CommandType::SetVolume(_) => "volume",
            CommandType::SelectNode(_) => "select",
            CommandType::PlayAnimation(_) => "play_animation",
            CommandType::StopAnimation => "stop_animation",
            CommandType::RotateView(_, _) => "rotate",
            CommandType::ZoomView(_) => "zoom",
            CommandType::Custom(name) => name,
        }
    }
}

/// A remote command from a mobile device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    pub id: String,
    pub device_id: DeviceId,
    pub session_id: SessionId,
    pub command_type: CommandType,
    pub timestamp: u64,
}

impl Command {
    /// Create a new command.
    pub fn new(device_id: DeviceId, session_id: SessionId, command_type: CommandType) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Self {
            id: uuid::Uuid::new_v4().to_string(),
            device_id,
            session_id,
            command_type,
            timestamp,
        }
    }

    /// Check if this command is valid.
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

/// A remote device that can send commands.
#[derive(Debug, Clone)]
pub struct RemoteDevice {
    pub id: DeviceId,
    pub name: String,
    pub device_type: String,
    pub connected: bool,
    pub last_command_time: Option<u64>,
}

impl RemoteDevice {
    /// Create a new remote device.
    pub fn new(id: DeviceId, name: String, device_type: String) -> Self {
        Self {
            id,
            name,
            device_type,
            connected: true,
            last_command_time: None,
        }
    }

    /// Mark device as connected.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Mark device as disconnected.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Handler for processing commands from remote devices.
pub struct CommandHandler {
    devices: Arc<RwLock<HashMap<DeviceId, RemoteDevice>>>,
    sessions: Arc<RwLock<HashMap<SessionId, DeviceId>>>,
    command_history: Arc<RwLock<Vec<Command>>>,
}

impl CommandHandler {
    /// Create a new command handler.
    pub fn new() -> Self {
        Self {
            devices: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            command_history: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Register a new remote device.
    pub async fn register_device(&self, device: RemoteDevice) -> MobileResult<()> {
        let mut devices = self.devices.write().await;
        if devices.contains_key(&device.id) {
            return Err(MobileError::InvalidState(
                format!("Device {} already registered", device.id),
            ));
        }
        devices.insert(device.id, device);
        Ok(())
    }

    /// Unregister a device.
    pub async fn unregister_device(&self, device_id: DeviceId) -> MobileResult<()> {
        let mut devices = self.devices.write().await;
        devices.remove(&device_id);
        Ok(())
    }

    /// Create a new session for a device.
    pub async fn create_session(&self, device_id: DeviceId) -> MobileResult<SessionId> {
        let devices = self.devices.read().await;
        if !devices.contains_key(&device_id) {
            return Err(MobileError::DeviceNotFound(device_id.to_string()));
        }
        drop(devices);

        let session_id = SessionId::new();
        let mut sessions = self.sessions.write().await;
        sessions.insert(session_id, device_id);
        Ok(session_id)
    }

    /// End a session.
    pub async fn end_session(&self, session_id: SessionId) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        sessions.remove(&session_id);
        Ok(())
    }

    /// Process a command from a remote device.
    pub async fn handle_command(&self, command: Command) -> MobileResult<()> {
        // Validate the command
        if !command.is_valid() {
            return Err(MobileError::CommandFailed("Invalid command".to_string()));
        }

        // Check if device is registered
        let devices = self.devices.read().await;
        let device = devices
            .get(&command.device_id)
            .ok_or_else(|| MobileError::DeviceNotFound(command.device_id.to_string()))?;

        if !device.connected {
            return Err(MobileError::InvalidState("Device not connected".to_string()));
        }

        drop(devices);

        // Check if session is valid
        let sessions = self.sessions.read().await;
        let session_device_id = sessions
            .get(&command.session_id)
            .ok_or_else(|| MobileError::SessionExpired(command.session_id.to_string()))?;

        if session_device_id != &command.device_id {
            return Err(MobileError::InvalidState(
                "Session does not match device".to_string(),
            ));
        }

        drop(sessions);

        // Record command in history
        let mut history = self.command_history.write().await;
        history.push(command);

        Ok(())
    }

    /// Get the command history.
    pub async fn get_history(&self) -> Vec<Command> {
        let history = self.command_history.read().await;
        history.clone()
    }

    /// Clear the command history.
    pub async fn clear_history(&self) {
        let mut history = self.command_history.write().await;
        history.clear();
    }

    /// Get the number of registered devices.
    pub async fn device_count(&self) -> usize {
        let devices = self.devices.read().await;
        devices.len()
    }

    /// Get a device by ID.
    pub async fn get_device(&self, device_id: DeviceId) -> MobileResult<RemoteDevice> {
        let devices = self.devices.read().await;
        devices
            .get(&device_id)
            .cloned()
            .ok_or_else(|| MobileError::DeviceNotFound(device_id.to_string()))
    }

    /// List all connected devices.
    pub async fn list_connected_devices(&self) -> Vec<RemoteDevice> {
        let devices = self.devices.read().await;
        devices
            .values()
            .filter(|d| d.connected)
            .cloned()
            .collect()
    }
}

impl Default for CommandHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_type_name() {
        assert_eq!(CommandType::Play.name(), "play");
        assert_eq!(CommandType::Pause.name(), "pause");
        assert_eq!(CommandType::Stop.name(), "stop");
        assert_eq!(CommandType::SetVolume(50).name(), "volume");
        assert_eq!(CommandType::SelectNode("node".to_string()).name(), "select");
        assert_eq!(CommandType::PlayAnimation("anim".to_string()).name(), "play_animation");
        assert_eq!(CommandType::StopAnimation.name(), "stop_animation");
        assert_eq!(CommandType::RotateView(1.0, 2.0).name(), "rotate");
        assert_eq!(CommandType::ZoomView(1.5).name(), "zoom");
    }

    #[test]
    fn test_command_creation() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let cmd = Command::new(device_id, session_id, CommandType::Play);

        assert_eq!(cmd.device_id, device_id);
        assert_eq!(cmd.session_id, session_id);
        assert_eq!(cmd.command_type, CommandType::Play);
        assert!(cmd.is_valid());
    }

    #[test]
    fn test_command_is_valid() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let cmd = Command::new(device_id, session_id, CommandType::Play);
        assert!(cmd.is_valid());
    }

    #[test]
    fn test_remote_device_creation() {
        let id = DeviceId::new();
        let device = RemoteDevice::new(id, "iPhone".to_string(), "iOS".to_string());

        assert_eq!(device.id, id);
        assert_eq!(device.name, "iPhone");
        assert_eq!(device.device_type, "iOS");
        assert!(device.connected);
    }

    #[test]
    fn test_remote_device_connect_disconnect() {
        let id = DeviceId::new();
        let mut device = RemoteDevice::new(id, "iPad".to_string(), "iOS".to_string());

        assert!(device.connected);
        device.disconnect();
        assert!(!device.connected);
        device.connect();
        assert!(device.connected);
    }

    #[tokio::test]
    async fn test_register_device() {
        let handler = CommandHandler::new();
        let device = RemoteDevice::new(DeviceId::new(), "Phone".to_string(), "iOS".to_string());

        handler.register_device(device.clone()).await.unwrap();
        assert_eq!(handler.device_count().await, 1);
    }

    #[tokio::test]
    async fn test_register_duplicate_device() {
        let handler = CommandHandler::new();
        let device = RemoteDevice::new(DeviceId::new(), "Phone".to_string(), "iOS".to_string());

        handler.register_device(device.clone()).await.unwrap();
        let result = handler.register_device(device).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_unregister_device() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        assert_eq!(handler.device_count().await, 1);

        handler.unregister_device(device_id).await.unwrap();
        assert_eq!(handler.device_count().await, 0);
    }

    #[tokio::test]
    async fn test_create_session() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        let session_id = handler.create_session(device_id).await.unwrap();
        assert_ne!(session_id, SessionId::default());
    }

    #[tokio::test]
    async fn test_create_session_nonexistent_device() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();

        let result = handler.create_session(device_id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_end_session() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        let session_id = handler.create_session(device_id).await.unwrap();

        handler.end_session(session_id).await.unwrap();
        // Verify session is closed by trying to use it
        let cmd = Command::new(device_id, session_id, CommandType::Play);
        let result = handler.handle_command(cmd).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_handle_valid_command() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        let session_id = handler.create_session(device_id).await.unwrap();

        let cmd = Command::new(device_id, session_id, CommandType::Play);
        handler.handle_command(cmd).await.unwrap();

        let history = handler.get_history().await;
        assert_eq!(history.len(), 1);
    }

    #[tokio::test]
    async fn test_handle_command_unregistered_device() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        let cmd = Command::new(device_id, session_id, CommandType::Play);
        let result = handler.handle_command(cmd).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_handle_command_expired_session() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();

        let invalid_session = SessionId::new();
        let cmd = Command::new(device_id, invalid_session, CommandType::Play);
        let result = handler.handle_command(cmd).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_command_history() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        let session_id = handler.create_session(device_id).await.unwrap();

        for _ in 0..5 {
            let cmd = Command::new(device_id, session_id, CommandType::Play);
            handler.handle_command(cmd).await.unwrap();
        }

        let history = handler.get_history().await;
        assert_eq!(history.len(), 5);
    }

    #[tokio::test]
    async fn test_clear_history() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device).await.unwrap();
        let session_id = handler.create_session(device_id).await.unwrap();

        let cmd = Command::new(device_id, session_id, CommandType::Play);
        handler.handle_command(cmd).await.unwrap();

        handler.clear_history().await;
        let history = handler.get_history().await;
        assert_eq!(history.len(), 0);
    }

    #[tokio::test]
    async fn test_get_device() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());

        handler.register_device(device.clone()).await.unwrap();
        let retrieved = handler.get_device(device_id).await.unwrap();

        assert_eq!(retrieved.id, device_id);
        assert_eq!(retrieved.name, "Phone");
    }

    #[tokio::test]
    async fn test_get_nonexistent_device() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();

        let result = handler.get_device(device_id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_list_connected_devices() {
        let handler = CommandHandler::new();
        let device1 = RemoteDevice::new(DeviceId::new(), "Phone1".to_string(), "iOS".to_string());
        let device2 = RemoteDevice::new(DeviceId::new(), "Phone2".to_string(), "Android".to_string());

        handler.register_device(device1.clone()).await.unwrap();
        handler.register_device(device2.clone()).await.unwrap();

        let connected = handler.list_connected_devices().await;
        assert_eq!(connected.len(), 2);
    }

    #[tokio::test]
    async fn test_list_connected_devices_filtered() {
        let handler = CommandHandler::new();
        let device_id = DeviceId::new();
        let mut device = RemoteDevice::new(device_id, "Phone".to_string(), "iOS".to_string());
        device.disconnect();

        handler.register_device(device).await.unwrap();

        let connected = handler.list_connected_devices().await;
        assert_eq!(connected.len(), 0);
    }

    #[test]
    fn test_command_serialization() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let cmd = Command::new(device_id, session_id, CommandType::Play);

        let json = serde_json::to_string(&cmd).unwrap();
        let deserialized: Command = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.device_id, device_id);
        assert_eq!(deserialized.session_id, session_id);
    }

    #[test]
    fn test_command_type_serialization() {
        let cmd_types = vec![
            CommandType::Play,
            CommandType::Pause,
            CommandType::Stop,
            CommandType::SetVolume(50),
            CommandType::SeekTo(1000),
        ];

        for cmd_type in cmd_types {
            let json = serde_json::to_string(&cmd_type).unwrap();
            let _deserialized: CommandType = serde_json::from_str(&json).unwrap();
        }
    }
}

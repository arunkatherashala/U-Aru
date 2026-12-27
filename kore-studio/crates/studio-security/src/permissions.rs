//! Permissions and RBAC module for access control

use crate::error::{Result, SecurityError};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Action that can be performed in the system
#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Read,
    Write,
    Delete,
    Execute,
    Manage,
    Custom(String),
}

impl Action {
    pub fn as_str(&self) -> &str {
        match self {
            Action::Read => "read",
            Action::Write => "write",
            Action::Delete => "delete",
            Action::Execute => "execute",
            Action::Manage => "manage",
            Action::Custom(s) => s,
        }
    }
}

/// Resource that permissions are granted for
#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum Resource {
    Project,
    Animation,
    Render,
    Settings,
    Users,
    Logs,
    Custom(String),
}

impl Resource {
    pub fn as_str(&self) -> &str {
        match self {
            Resource::Project => "project",
            Resource::Animation => "animation",
            Resource::Render => "render",
            Resource::Settings => "settings",
            Resource::Users => "users",
            Resource::Logs => "logs",
            Resource::Custom(s) => s,
        }
    }
}

/// Permission for action on resource
#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Permission {
    pub action: Action,
    pub resource: Resource,
}

impl Permission {
    pub fn new(action: Action, resource: Resource) -> Self {
        Self { action, resource }
    }

    pub fn to_string(&self) -> String {
        format!("{}:{}", self.action.as_str(), self.resource.as_str())
    }
}

/// Role with associated permissions
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Role {
    pub name: String,
    pub description: String,
    pub permissions: HashSet<Permission>,
}

impl Role {
    pub fn new(name: String, description: String) -> Self {
        Self {
            name,
            description,
            permissions: HashSet::new(),
        }
    }

    pub fn add_permission(&mut self, permission: Permission) {
        self.permissions.insert(permission);
    }

    pub fn remove_permission(&mut self, permission: &Permission) {
        self.permissions.remove(permission);
    }

    pub fn has_permission(&self, permission: &Permission) -> bool {
        self.permissions.contains(permission)
    }
}

/// User with assigned roles
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub user_id: String,
    pub roles: HashSet<String>,
}

impl User {
    pub fn new(user_id: String) -> Self {
        Self {
            user_id,
            roles: HashSet::new(),
        }
    }

    pub fn add_role(&mut self, role: String) {
        self.roles.insert(role);
    }

    pub fn remove_role(&mut self, role: &str) {
        self.roles.remove(role);
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.contains(role)
    }
}

/// Permission manager for RBAC
pub struct PermissionManager {
    roles: HashMap<String, Role>,
    users: HashMap<String, User>,
}

impl PermissionManager {
    pub fn new() -> Self {
        Self {
            roles: HashMap::new(),
            users: HashMap::new(),
        }
    }

    /// Create a new role
    pub fn create_role(&mut self, role: Role) -> Result<()> {
        if self.roles.contains_key(&role.name) {
            return Err(SecurityError::InvalidPermission(
                format!("Role {} already exists", role.name),
            ));
        }
        self.roles.insert(role.name.clone(), role);
        Ok(())
    }

    /// Add permission to role
    pub fn grant_permission(&mut self, role_name: &str, permission: Permission) -> Result<()> {
        let role = self
            .roles
            .get_mut(role_name)
            .ok_or(SecurityError::InvalidPermission(
                format!("Role {} not found", role_name),
            ))?;
        role.add_permission(permission);
        Ok(())
    }

    /// Remove permission from role
    pub fn revoke_permission(&mut self, role_name: &str, permission: &Permission) -> Result<()> {
        let role = self
            .roles
            .get_mut(role_name)
            .ok_or(SecurityError::InvalidPermission(
                format!("Role {} not found", role_name),
            ))?;
        role.remove_permission(permission);
        Ok(())
    }

    /// Create user
    pub fn create_user(&mut self, user_id: String) -> Result<()> {
        if self.users.contains_key(&user_id) {
            return Err(SecurityError::InvalidPermission(
                format!("User {} already exists", user_id),
            ));
        }
        self.users.insert(user_id.clone(), User::new(user_id));
        Ok(())
    }

    /// Assign role to user
    pub fn assign_role(&mut self, user_id: &str, role_name: &str) -> Result<()> {
        if !self.roles.contains_key(role_name) {
            return Err(SecurityError::InvalidPermission(
                format!("Role {} not found", role_name),
            ));
        }

        let user = self
            .users
            .get_mut(user_id)
            .ok_or(SecurityError::InvalidPermission(
                format!("User {} not found", user_id),
            ))?;
        user.add_role(role_name.to_string());
        Ok(())
    }

    /// Remove role from user
    pub fn revoke_role(&mut self, user_id: &str, role_name: &str) -> Result<()> {
        let user = self
            .users
            .get_mut(user_id)
            .ok_or(SecurityError::InvalidPermission(
                format!("User {} not found", user_id),
            ))?;
        user.remove_role(role_name);
        Ok(())
    }

    /// Check if user has permission
    pub fn check_permission(&self, user_id: &str, permission: &Permission) -> bool {
        let user = match self.users.get(user_id) {
            Some(u) => u,
            None => return false,
        };

        for role_name in &user.roles {
            if let Some(role) = self.roles.get(role_name) {
                if role.has_permission(permission) {
                    return true;
                }
            }
        }

        false
    }

    /// Get all permissions for user
    pub fn get_user_permissions(&self, user_id: &str) -> HashSet<Permission> {
        let mut permissions = HashSet::new();

        if let Some(user) = self.users.get(user_id) {
            for role_name in &user.roles {
                if let Some(role) = self.roles.get(role_name) {
                    permissions.extend(role.permissions.iter().cloned());
                }
            }
        }

        permissions
    }

    /// Get role
    pub fn get_role(&self, role_name: &str) -> Result<Role> {
        self.roles
            .get(role_name)
            .cloned()
            .ok_or(SecurityError::InvalidPermission(
                format!("Role {} not found", role_name),
            ))
    }

    /// List all roles
    pub fn list_roles(&self) -> Vec<Role> {
        self.roles.values().cloned().collect()
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_as_str() {
        assert_eq!(Action::Read.as_str(), "read");
        assert_eq!(Action::Write.as_str(), "write");
        assert_eq!(Action::Delete.as_str(), "delete");
    }

    #[test]
    fn test_resource_as_str() {
        assert_eq!(Resource::Project.as_str(), "project");
        assert_eq!(Resource::Animation.as_str(), "animation");
    }

    #[test]
    fn test_permission_creation() {
        let perm = Permission::new(Action::Read, Resource::Project);
        assert_eq!(perm.to_string(), "read:project");
    }

    #[test]
    fn test_permission_custom_action() {
        let perm = Permission::new(
            Action::Custom("approve".to_string()),
            Resource::Project,
        );
        assert_eq!(perm.to_string(), "approve:project");
    }

    #[test]
    fn test_role_creation() {
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        assert_eq!(role.name, "admin");
        assert!(role.permissions.is_empty());
    }

    #[test]
    fn test_role_add_permission() {
        let mut role = Role::new("admin".to_string(), "Administrator".to_string());
        let perm = Permission::new(Action::Read, Resource::Project);
        role.add_permission(perm.clone());
        assert!(role.has_permission(&perm));
    }

    #[test]
    fn test_role_remove_permission() {
        let mut role = Role::new("admin".to_string(), "Administrator".to_string());
        let perm = Permission::new(Action::Read, Resource::Project);
        role.add_permission(perm.clone());
        role.remove_permission(&perm);
        assert!(!role.has_permission(&perm));
    }

    #[test]
    fn test_user_creation() {
        let user = User::new("user1".to_string());
        assert_eq!(user.user_id, "user1");
        assert!(user.roles.is_empty());
    }

    #[test]
    fn test_user_add_role() {
        let mut user = User::new("user1".to_string());
        user.add_role("admin".to_string());
        assert!(user.has_role("admin"));
    }

    #[test]
    fn test_user_remove_role() {
        let mut user = User::new("user1".to_string());
        user.add_role("admin".to_string());
        user.remove_role("admin");
        assert!(!user.has_role("admin"));
    }

    #[test]
    fn test_permission_manager_create_role() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        assert!(manager.create_role(role).is_ok());
    }

    #[test]
    fn test_permission_manager_create_duplicate_role() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role.clone()).unwrap();
        assert!(manager.create_role(role).is_err());
    }

    #[test]
    fn test_permission_manager_grant_permission() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();

        let perm = Permission::new(Action::Read, Resource::Project);
        assert!(manager.grant_permission("admin", perm).is_ok());
    }

    #[test]
    fn test_permission_manager_grant_to_nonexistent_role() {
        let mut manager = PermissionManager::new();
        let perm = Permission::new(Action::Read, Resource::Project);
        assert!(manager.grant_permission("admin", perm).is_err());
    }

    #[test]
    fn test_permission_manager_revoke_permission() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();

        let perm = Permission::new(Action::Read, Resource::Project);
        manager.grant_permission("admin", perm.clone()).unwrap();
        assert!(manager.revoke_permission("admin", &perm).is_ok());
    }

    #[test]
    fn test_permission_manager_create_user() {
        let mut manager = PermissionManager::new();
        assert!(manager.create_user("user1".to_string()).is_ok());
    }

    #[test]
    fn test_permission_manager_create_duplicate_user() {
        let mut manager = PermissionManager::new();
        manager.create_user("user1".to_string()).unwrap();
        assert!(manager.create_user("user1".to_string()).is_err());
    }

    #[test]
    fn test_permission_manager_assign_role() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();
        manager.create_user("user1".to_string()).unwrap();

        assert!(manager.assign_role("user1", "admin").is_ok());
    }

    #[test]
    fn test_permission_manager_assign_nonexistent_role() {
        let mut manager = PermissionManager::new();
        manager.create_user("user1".to_string()).unwrap();
        assert!(manager.assign_role("user1", "admin").is_err());
    }

    #[test]
    fn test_permission_manager_assign_role_to_nonexistent_user() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();
        assert!(manager.assign_role("user1", "admin").is_err());
    }

    #[test]
    fn test_permission_manager_revoke_role() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();
        manager.create_user("user1".to_string()).unwrap();
        manager.assign_role("user1", "admin").unwrap();

        assert!(manager.revoke_role("user1", "admin").is_ok());
    }

    #[test]
    fn test_permission_manager_check_permission() {
        let mut manager = PermissionManager::new();
        let mut role = Role::new("admin".to_string(), "Administrator".to_string());
        let perm = Permission::new(Action::Read, Resource::Project);
        role.add_permission(perm.clone());

        manager.create_role(role).unwrap();
        manager.create_user("user1".to_string()).unwrap();
        manager.assign_role("user1", "admin").unwrap();

        assert!(manager.check_permission("user1", &perm));
    }

    #[test]
    fn test_permission_manager_check_permission_denied() {
        let mut manager = PermissionManager::new();
        let role = Role::new("viewer".to_string(), "Viewer".to_string());
        manager.create_role(role).unwrap();
        manager.create_user("user1".to_string()).unwrap();
        manager.assign_role("user1", "viewer").unwrap();

        let perm = Permission::new(Action::Write, Resource::Project);
        assert!(!manager.check_permission("user1", &perm));
    }

    #[test]
    fn test_permission_manager_get_user_permissions() {
        let mut manager = PermissionManager::new();
        let mut role = Role::new("admin".to_string(), "Administrator".to_string());
        let perm1 = Permission::new(Action::Read, Resource::Project);
        let perm2 = Permission::new(Action::Write, Resource::Project);
        role.add_permission(perm1.clone());
        role.add_permission(perm2.clone());

        manager.create_role(role).unwrap();
        manager.create_user("user1".to_string()).unwrap();
        manager.assign_role("user1", "admin").unwrap();

        let perms = manager.get_user_permissions("user1");
        assert!(perms.contains(&perm1));
        assert!(perms.contains(&perm2));
    }

    #[test]
    fn test_permission_manager_get_role() {
        let mut manager = PermissionManager::new();
        let role = Role::new("admin".to_string(), "Administrator".to_string());
        manager.create_role(role).unwrap();

        let retrieved = manager.get_role("admin").unwrap();
        assert_eq!(retrieved.name, "admin");
    }

    #[test]
    fn test_permission_manager_get_nonexistent_role() {
        let manager = PermissionManager::new();
        assert!(manager.get_role("admin").is_err());
    }

    #[test]
    fn test_permission_manager_list_roles() {
        let mut manager = PermissionManager::new();
        let role1 = Role::new("admin".to_string(), "Administrator".to_string());
        let role2 = Role::new("viewer".to_string(), "Viewer".to_string());

        manager.create_role(role1).unwrap();
        manager.create_role(role2).unwrap();

        let roles = manager.list_roles();
        assert_eq!(roles.len(), 2);
    }

    #[test]
    fn test_multiple_roles_permission_union() {
        let mut manager = PermissionManager::new();

        let mut role1 = Role::new("reader".to_string(), "Reader".to_string());
        role1.add_permission(Permission::new(Action::Read, Resource::Project));

        let mut role2 = Role::new("writer".to_string(), "Writer".to_string());
        role2.add_permission(Permission::new(Action::Write, Resource::Project));

        manager.create_role(role1).unwrap();
        manager.create_role(role2).unwrap();
        manager.create_user("user1".to_string()).unwrap();
        manager.assign_role("user1", "reader").unwrap();
        manager.assign_role("user1", "writer").unwrap();

        let perms = manager.get_user_permissions("user1");
        assert_eq!(perms.len(), 2);
    }
}

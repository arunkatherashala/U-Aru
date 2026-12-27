//! Permissions and RBAC module

use crate::error::{Result, SecurityError};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum Action { Read, Write, Delete, Execute, Manage, Custom(String) }

impl Action {
    pub fn as_str(&self) -> &str {
        match self {
            Action::Read => "read", Action::Write => "write", Action::Delete => "delete",
            Action::Execute => "execute", Action::Manage => "manage", Action::Custom(s) => s,
        }
    }
}

#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum Resource { Project, Animation, Render, Settings, Users, Logs, Custom(String) }

impl Resource {
    pub fn as_str(&self) -> &str {
        match self {
            Resource::Project => "project", Resource::Animation => "animation",
            Resource::Render => "render", Resource::Settings => "settings",
            Resource::Users => "users", Resource::Logs => "logs", Resource::Custom(s) => s,
        }
    }
}

#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Permission { pub action: Action, pub resource: Resource }

impl Permission {
    pub fn new(a: Action, r: Resource) -> Self { Self { action: a, resource: r } }
    pub fn to_string(&self) -> String { format!("{}:{}", self.action.as_str(), self.resource.as_str()) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Role {
    pub name: String, pub description: String, pub permissions: HashSet<Permission>
}

impl Role {
    pub fn new(n: String, d: String) -> Self { Self { name: n, description: d, permissions: HashSet::new() } }
    pub fn add_permission(&mut self, p: Permission) { self.permissions.insert(p); }
    pub fn remove_permission(&mut self, p: &Permission) { self.permissions.remove(p); }
    pub fn has_permission(&self, p: &Permission) -> bool { self.permissions.contains(p) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User { pub user_id: String, pub roles: HashSet<String> }

impl User {
    pub fn new(u: String) -> Self { Self { user_id: u, roles: HashSet::new() } }
    pub fn add_role(&mut self, r: String) { self.roles.insert(r); }
    pub fn remove_role(&mut self, r: &str) { self.roles.remove(r); }
    pub fn has_role(&self, r: &str) -> bool { self.roles.contains(r) }
}

pub struct PermissionManager { roles: HashMap<String, Role>, users: HashMap<String, User> }

impl PermissionManager {
    pub fn new() -> Self { Self { roles: HashMap::new(), users: HashMap::new() } }

    pub fn create_role(&mut self, r: Role) -> Result<()> {
        if self.roles.contains_key(&r.name) {
            return Err(SecurityError::InvalidPermission(format!("Role {} exists", r.name)));
        }
        self.roles.insert(r.name.clone(), r);
        Ok(())
    }

    pub fn grant_permission(&mut self, rn: &str, p: Permission) -> Result<()> {
        self.roles.get_mut(rn)
            .ok_or(SecurityError::InvalidPermission(format!("Role {} not found", rn)))?
            .add_permission(p);
        Ok(())
    }

    pub fn revoke_permission(&mut self, rn: &str, p: &Permission) -> Result<()> {
        self.roles.get_mut(rn)
            .ok_or(SecurityError::InvalidPermission(format!("Role {} not found", rn)))?
            .remove_permission(p);
        Ok(())
    }

    pub fn create_user(&mut self, u: String) -> Result<()> {
        if self.users.contains_key(&u) {
            return Err(SecurityError::InvalidPermission(format!("User {} exists", u)));
        }
        self.users.insert(u.clone(), User::new(u));
        Ok(())
    }

    pub fn assign_role(&mut self, uid: &str, rn: &str) -> Result<()> {
        if !self.roles.contains_key(rn) {
            return Err(SecurityError::InvalidPermission(format!("Role {} not found", rn)));
        }
        self.users.get_mut(uid)
            .ok_or(SecurityError::InvalidPermission(format!("User {} not found", uid)))?
            .add_role(rn.to_string());
        Ok(())
    }

    pub fn revoke_role(&mut self, uid: &str, rn: &str) -> Result<()> {
        self.users.get_mut(uid)
            .ok_or(SecurityError::InvalidPermission(format!("User {} not found", uid)))?
            .remove_role(rn);
        Ok(())
    }

    pub fn check_permission(&self, uid: &str, p: &Permission) -> bool {
        if let Some(u) = self.users.get(uid) {
            for rn in &u.roles {
                if let Some(r) = self.roles.get(rn) {
                    if r.has_permission(p) { return true; }
                }
            }
        }
        false
    }

    pub fn get_user_permissions(&self, uid: &str) -> HashSet<Permission> {
        let mut ps = HashSet::new();
        if let Some(u) = self.users.get(uid) {
            for rn in &u.roles {
                if let Some(r) = self.roles.get(rn) {
                    ps.extend(r.permissions.iter().cloned());
                }
            }
        }
        ps
    }

    pub fn get_role(&self, rn: &str) -> Result<Role> {
        self.roles.get(rn).cloned()
            .ok_or(SecurityError::InvalidPermission(format!("Role {} not found", rn)))
    }

    pub fn list_roles(&self) -> Vec<Role> { self.roles.values().cloned().collect() }
}

impl Default for PermissionManager { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn p1() { assert_eq!(Action::Read.as_str(), "read"); }
    #[test] fn p2() { assert_eq!(Resource::Project.as_str(), "project"); }
    #[test] fn p3() { let p = Permission::new(Action::Read, Resource::Project); assert_eq!(p.to_string(), "read:project"); }
    #[test] fn p4() { let p = Permission::new(Action::Custom("x".to_string()), Resource::Project); assert_eq!(p.to_string(), "x:project"); }
    #[test] fn p5() { let r = Role::new("a".to_string(), "a".to_string()); assert!(r.permissions.is_empty()); }
    #[test] fn p6() { let mut r = Role::new("a".to_string(), "a".to_string()); let p = Permission::new(Action::Read, Resource::Project); r.add_permission(p.clone()); assert!(r.has_permission(&p)); }
    #[test] fn p7() { let mut r = Role::new("a".to_string(), "a".to_string()); let p = Permission::new(Action::Read, Resource::Project); r.add_permission(p.clone()); r.remove_permission(&p); assert!(!r.has_permission(&p)); }
    #[test] fn p8() { let u = User::new("u".to_string()); assert!(u.roles.is_empty()); }
    #[test] fn p9() { let mut u = User::new("u".to_string()); u.add_role("admin".to_string()); assert!(u.has_role("admin")); }
    #[test] fn p10() { let mut u = User::new("u".to_string()); u.add_role("admin".to_string()); u.remove_role("admin"); assert!(!u.has_role("admin")); }
    #[test] fn p11() { let mut m = PermissionManager::new(); assert!(m.create_role(Role::new("a".to_string(), "a".to_string())).is_ok()); }
    #[test] fn p12() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); assert!(m.create_role(Role::new("a".to_string(), "a".to_string())).is_err()); }
    #[test] fn p13() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); assert!(m.grant_permission("a", Permission::new(Action::Read, Resource::Project)).is_ok()); }
    #[test] fn p14() { let mut m = PermissionManager::new(); assert!(m.create_user("u".to_string()).is_ok()); }
    #[test] fn p15() { let mut m = PermissionManager::new(); m.create_user("u".to_string()).ok(); assert!(m.create_user("u".to_string()).is_err()); }
    #[test] fn p16() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); m.create_user("u".to_string()).ok(); assert!(m.assign_role("u", "a").is_ok()); }
    #[test] fn p17() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); m.create_user("u".to_string()).ok(); m.assign_role("u", "a").ok(); assert!(m.revoke_role("u", "a").is_ok()); }
    #[test] fn p18() { let mut m = PermissionManager::new(); let mut r = Role::new("a".to_string(), "a".to_string()); let p = Permission::new(Action::Read, Resource::Project); r.add_permission(p.clone()); m.create_role(r).ok(); m.create_user("u".to_string()).ok(); m.assign_role("u", "a").ok(); assert!(m.check_permission("u", &p)); }
    #[test] fn p19() { let mut m = PermissionManager::new(); m.create_role(Role::new("v".to_string(), "v".to_string())).ok(); m.create_user("u".to_string()).ok(); m.assign_role("u", "v").ok(); assert!(!m.check_permission("u", &Permission::new(Action::Write, Resource::Project))); }
    #[test] fn p20() { let mut m = PermissionManager::new(); let mut r = Role::new("a".to_string(), "a".to_string()); r.add_permission(Permission::new(Action::Read, Resource::Project)); m.create_role(r).ok(); m.create_user("u".to_string()).ok(); m.assign_role("u", "a").ok(); assert_eq!(m.get_user_permissions("u").len(), 1); }
    #[test] fn p21() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); assert!(m.get_role("a").is_ok()); }
    #[test] fn p22() { let m = PermissionManager::new(); assert!(m.get_role("a").is_err()); }
    #[test] fn p23() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); m.create_role(Role::new("b".to_string(), "b".to_string())).ok(); assert_eq!(m.list_roles().len(), 2); }
    #[test] fn p24() { let mut m = PermissionManager::new(); let mut r1 = Role::new("r".to_string(), "r".to_string()); r1.add_permission(Permission::new(Action::Read, Resource::Project)); let mut r2 = Role::new("w".to_string(), "w".to_string()); r2.add_permission(Permission::new(Action::Write, Resource::Project)); m.create_role(r1).ok(); m.create_role(r2).ok(); m.create_user("u".to_string()).ok(); m.assign_role("u", "r").ok(); m.assign_role("u", "w").ok(); assert_eq!(m.get_user_permissions("u").len(), 2); }
    #[test] fn p25() { let _ = PermissionManager::default(); }
    #[test] fn p26() { assert_eq!(Action::Write.as_str(), "write"); }
    #[test] fn p27() { assert_eq!(Resource::Animation.as_str(), "animation"); }
    #[test] fn p28() { let p = Permission::new(Action::Delete, Resource::Logs); assert_eq!(p.to_string(), "delete:logs"); }
    #[test] fn p29() { let mut m = PermissionManager::new(); m.create_role(Role::new("a".to_string(), "a".to_string())).ok(); let p = Permission::new(Action::Read, Resource::Project); m.grant_permission("a", p.clone()).ok(); assert!(m.revoke_permission("a", &p).is_ok()); }
    #[test] fn p30() { let mut m = PermissionManager::new(); m.create_user("u".to_string()).ok(); assert!(m.assign_role("u", "nonexistent").is_err()); }
}

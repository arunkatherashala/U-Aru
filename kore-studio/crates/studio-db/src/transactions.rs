use std::sync::Arc;
use parking_lot::RwLock;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus { Pending, Active, Committed, RolledBack, Failed, }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationLevel { ReadUncommitted, ReadCommitted, RepeatableRead, Serializable, }

#[derive(Debug, Clone)]
pub struct Operation {
    pub id: String,
    pub op_type: OperationType,
    pub collection: String,
    pub document_id: String,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationType { Insert, Update, Delete, }

impl Operation {
    pub fn insert(collection: impl Into<String>, doc_id: impl Into<String>, data: serde_json::Value) -> Self {
        Operation { id: Uuid::new_v4().to_string(), op_type: OperationType::Insert, collection: collection.into(), document_id: doc_id.into(), data: Some(data), }
    }

    pub fn update(collection: impl Into<String>, doc_id: impl Into<String>, data: serde_json::Value) -> Self {
        Operation { id: Uuid::new_v4().to_string(), op_type: OperationType::Update, collection: collection.into(), document_id: doc_id.into(), data: Some(data), }
    }

    pub fn delete(collection: impl Into<String>, doc_id: impl Into<String>) -> Self {
        Operation { id: Uuid::new_v4().to_string(), op_type: OperationType::Delete, collection: collection.into(), document_id: doc_id.into(), data: None, }
    }
}

pub struct Transaction {
    id: String,
    status: Arc<RwLock<TransactionStatus>>,
    isolation_level: IsolationLevel,
    operations: Arc<RwLock<Vec<Operation>>>,
    start_time: DateTime<Utc>,
    operations_lock: Arc<RwLock<bool>>,
}

impl Transaction {
    pub fn new(isolation_level: IsolationLevel) -> Self {
        Transaction {
            id: Uuid::new_v4().to_string(),
            status: Arc::new(RwLock::new(TransactionStatus::Pending)),
            isolation_level,
            operations: Arc::new(RwLock::new(Vec::new())),
            start_time: Utc::now(),
            operations_lock: Arc::new(RwLock::new(false)),
        }
    }

    pub fn id(&self) -> &str { &self.id }
    pub fn status(&self) -> TransactionStatus { *self.status.read() }
    pub fn isolation_level(&self) -> IsolationLevel { self.isolation_level }

    pub fn start(&self) -> Result<(), String> {
        let mut status = self.status.write();
        if *status != TransactionStatus::Pending { return Err("Already started".to_string()); }
        *status = TransactionStatus::Active;
        Ok(())
    }

    pub fn add_operation(&self, operation: Operation) -> Result<String, String> {
        if self.status() != TransactionStatus::Active { return Err("Not active".to_string()); }
        let op_id = operation.id.clone();
        self.operations.write().push(operation);
        Ok(op_id)
    }

    pub fn operation_count(&self) -> usize { self.operations.read().len() }
    pub fn operations(&self) -> Vec<Operation> { self.operations.read().clone() }

    pub fn commit(&self) -> Result<(), String> {
        let mut status = self.status.write();
        if *status != TransactionStatus::Active { return Err("Cannot commit".to_string()); }
        *status = TransactionStatus::Committed;
        Ok(())
    }

    pub fn rollback(&self) -> Result<(), String> {
        let mut status = self.status.write();
        if *status != TransactionStatus::Committed {
            *status = TransactionStatus::RolledBack;
            self.operations.write().clear();
            Ok(())
        } else {
            Err("Cannot rollback committed".to_string())
        }
    }

    pub fn fail(&self) { *self.status.write() = TransactionStatus::Failed; }
    pub fn start_time(&self) -> &DateTime<Utc> { &self.start_time }
    pub fn duration_seconds(&self) -> i64 { (Utc::now() - self.start_time).num_seconds() }
}

impl Clone for Transaction {
    fn clone(&self) -> Self {
        Transaction {
            id: self.id.clone(),
            status: Arc::clone(&self.status),
            isolation_level: self.isolation_level,
            operations: Arc::clone(&self.operations),
            start_time: self.start_time,
            operations_lock: Arc::clone(&self.operations_lock),
        }
    }
}

pub struct TransactionManager {
    transactions: Arc<RwLock<HashMap<String, Transaction>>>,
}

impl TransactionManager {
    pub fn new() -> Self {
        TransactionManager {
            transactions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn begin(&self, isolation_level: IsolationLevel) -> Result<Transaction, String> {
        let tx = Transaction::new(isolation_level);
        tx.start()?;
        let tx_id = tx.id().to_string();
        self.transactions.write().insert(tx_id, tx.clone());
        Ok(tx)
    }

    pub fn get_transaction(&self, tx_id: &str) -> Option<Transaction> {
        self.transactions.read().get(tx_id).cloned()
    }

    pub fn commit_transaction(&self, tx_id: &str) -> Result<(), String> {
        let tx = self.transactions.read().get(tx_id).ok_or_else(|| "Not found".to_string())?.clone();
        tx.commit()?;
        Ok(())
    }

    pub fn rollback_transaction(&self, tx_id: &str) -> Result<(), String> {
        let tx = self.transactions.read().get(tx_id).ok_or_else(|| "Not found".to_string())?.clone();
        tx.rollback()?;
        Ok(())
    }

    pub fn active_transactions(&self) -> Vec<Transaction> {
        self.transactions.read().values().filter(|tx| tx.status() == TransactionStatus::Active).cloned().collect()
    }

    pub fn transaction_count(&self) -> usize { self.transactions.read().len() }

    pub fn clear_completed(&self) {
        let mut txs = self.transactions.write();
        txs.retain(|_, tx| matches!(tx.status(), TransactionStatus::Pending | TransactionStatus::Active));
    }
}

impl Default for TransactionManager {
    fn default() -> Self { Self::new() }
}

impl Clone for TransactionManager {
    fn clone(&self) -> Self {
        TransactionManager {
            transactions: Arc::clone(&self.transactions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_op_insert() { let o = Operation::insert("users", "u1", serde_json::json!({"name": "A"})); assert_eq!(o.op_type, OperationType::Insert); }
    #[test] fn test_op_update() { let o = Operation::update("users", "u1", serde_json::json!({"name": "B"})); assert_eq!(o.op_type, OperationType::Update); }
    #[test] fn test_op_delete() { let o = Operation::delete("users", "u1"); assert_eq!(o.op_type, OperationType::Delete); }
    #[test] fn test_tx_new() { let t = Transaction::new(IsolationLevel::ReadCommitted); assert_eq!(t.status(), TransactionStatus::Pending); }
    #[test] fn test_tx_start() { let t = Transaction::new(IsolationLevel::ReadCommitted); assert!(t.start().is_ok()); assert_eq!(t.status(), TransactionStatus::Active); }
    #[test] fn test_tx_add_op() { let t = Transaction::new(IsolationLevel::ReadCommitted); t.start().unwrap(); let o = Operation::insert("users", "u1", serde_json::json!({"name": "C"})); assert!(t.add_operation(o).is_ok()); assert_eq!(t.operation_count(), 1); }
    #[test] fn test_tx_commit() { let t = Transaction::new(IsolationLevel::ReadCommitted); t.start().unwrap(); assert!(t.commit().is_ok()); assert_eq!(t.status(), TransactionStatus::Committed); }
    #[test] fn test_tx_rollback() { let t = Transaction::new(IsolationLevel::ReadCommitted); t.start().unwrap(); t.add_operation(Operation::insert("users", "u1", serde_json::json!({"name": "D"}))).unwrap(); assert!(t.rollback().is_ok()); assert_eq!(t.status(), TransactionStatus::RolledBack); }
    #[test] fn test_tx_fail() { let t = Transaction::new(IsolationLevel::ReadCommitted); t.start().unwrap(); t.fail(); assert_eq!(t.status(), TransactionStatus::Failed); }
    #[test] fn test_tx_clone() { let t1 = Transaction::new(IsolationLevel::Serializable); t1.start().unwrap(); let t2 = t1.clone(); assert_eq!(t1.id(), t2.id()); }
    #[test] fn test_mgr_new() { let m = TransactionManager::new(); assert_eq!(m.transaction_count(), 0); }
    #[test] fn test_mgr_begin() { let m = TransactionManager::new(); assert!(m.begin(IsolationLevel::ReadCommitted).is_ok()); assert_eq!(m.transaction_count(), 1); }
    #[test] fn test_mgr_get() { let m = TransactionManager::new(); let t = m.begin(IsolationLevel::ReadCommitted).unwrap(); let tid = t.id().to_string(); assert!(m.get_transaction(&tid).is_some()); }
    #[test] fn test_mgr_commit() { let m = TransactionManager::new(); let t = m.begin(IsolationLevel::ReadCommitted).unwrap(); let tid = t.id().to_string(); assert!(m.commit_transaction(&tid).is_ok()); }
    #[test] fn test_mgr_rollback() { let m = TransactionManager::new(); let t = m.begin(IsolationLevel::ReadCommitted).unwrap(); let tid = t.id().to_string(); assert!(m.rollback_transaction(&tid).is_ok()); }
    #[test] fn test_mgr_active() { let m = TransactionManager::new(); m.begin(IsolationLevel::ReadCommitted).unwrap(); m.begin(IsolationLevel::Serializable).unwrap(); assert_eq!(m.active_transactions().len(), 2); }
    #[test] fn test_mgr_clear() { let m = TransactionManager::new(); let t1 = m.begin(IsolationLevel::ReadCommitted).unwrap(); let tid1 = t1.id().to_string(); m.commit_transaction(&tid1).unwrap(); m.clear_completed(); assert_eq!(m.transaction_count(), 0); }
    #[test] fn test_isolation_all() { let _ = IsolationLevel::ReadUncommitted; let _ = IsolationLevel::ReadCommitted; let _ = IsolationLevel::RepeatableRead; let _ = IsolationLevel::Serializable; }
    #[test] fn test_status_all() { let _ = TransactionStatus::Pending; let _ = TransactionStatus::Active; let _ = TransactionStatus::Committed; let _ = TransactionStatus::RolledBack; }
    #[test] fn test_mgr_clone() { let m1 = TransactionManager::new(); m1.begin(IsolationLevel::ReadCommitted).unwrap(); let m2 = m1.clone(); assert_eq!(m2.transaction_count(), 1); }
    #[test] fn test_op_unique_ids() { let o1 = Operation::insert("users", "u1", serde_json::json!({"name": "E"})); let o2 = Operation::insert("users", "u2", serde_json::json!({"name": "F"})); assert_ne!(o1.id, o2.id); }
    #[test] fn test_tx_unique_ids() { let t1 = Transaction::new(IsolationLevel::ReadCommitted); let t2 = Transaction::new(IsolationLevel::ReadCommitted); assert_ne!(t1.id(), t2.id()); }
}

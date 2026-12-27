//! Transaction management for database operations
use std::sync::Arc;
use parking_lot::RwLock;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// Transaction status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus {
    Pending,
    Active,
    Committed,
    RolledBack,
    Failed,
}

/// Transaction isolation level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationLevel {
    ReadUncommitted,
    ReadCommitted,
    RepeatableRead,
    Serializable,
}

/// Individual operation within a transaction
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: String,
    pub op_type: OperationType,
    pub collection: String,
    pub document_id: String,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationType {
    Insert,
    Update,
    Delete,
}

impl Operation {
    pub fn insert(collection: impl Into<String>, doc_id: impl Into<String>, data: serde_json::Value) -> Self {
        Operation {
            id: Uuid::new_v4().to_string(),
            op_type: OperationType::Insert,
            collection: collection.into(),
            document_id: doc_id.into(),
            data: Some(data),
        }
    }

    pub fn update(collection: impl Into<String>, doc_id: impl Into<String>, data: serde_json::Value) -> Self {
        Operation {
            id: Uuid::new_v4().to_string(),
            op_type: OperationType::Update,
            collection: collection.into(),
            document_id: doc_id.into(),
            data: Some(data),
        }
    }

    pub fn delete(collection: impl Into<String>, doc_id: impl Into<String>) -> Self {
        Operation {
            id: Uuid::new_v4().to_string(),
            op_type: OperationType::Delete,
            collection: collection.into(),
            document_id: doc_id.into(),
            data: None,
        }
    }
}

/// Database transaction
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

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn status(&self) -> TransactionStatus {
        *self.status.read()
    }

    pub fn isolation_level(&self) -> IsolationLevel {
        self.isolation_level
    }

    pub fn start(&self) -> Result<(), String> {
        let mut status = self.status.write();
        if *status != TransactionStatus::Pending {
            return Err("Transaction already started".to_string());
        }
        *status = TransactionStatus::Active;
        Ok(())
    }

    pub fn add_operation(&self, operation: Operation) -> Result<String, String> {
        if self.status() != TransactionStatus::Active {
            return Err("Transaction is not active".to_string());
        }

        let op_id = operation.id.clone();
        self.operations.write().push(operation);
        Ok(op_id)
    }

    pub fn operation_count(&self) -> usize {
        self.operations.read().len()
    }

    pub fn operations(&self) -> Vec<Operation> {
        self.operations.read().clone()
    }

    pub fn commit(&self) -> Result<(), String> {
        let mut status = self.status.write();
        if *status != TransactionStatus::Active {
            return Err("Cannot commit inactive transaction".to_string());
        }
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
            Err("Cannot rollback committed transaction".to_string())
        }
    }

    pub fn fail(&self) {
        *self.status.write() = TransactionStatus::Failed;
    }

    pub fn start_time(&self) -> &DateTime<Utc> {
        &self.start_time
    }

    pub fn duration_seconds(&self) -> i64 {
        (Utc::now() - self.start_time).num_seconds()
    }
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

/// Transaction manager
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
        let tx = self
            .transactions
            .read()
            .get(tx_id)
            .ok_or_else(|| format!("Transaction '{}' not found", tx_id))?
            .clone();

        tx.commit()?;
        Ok(())
    }

    pub fn rollback_transaction(&self, tx_id: &str) -> Result<(), String> {
        let tx = self
            .transactions
            .read()
            .get(tx_id)
            .ok_or_else(|| format!("Transaction '{}' not found", tx_id))?
            .clone();

        tx.rollback()?;
        Ok(())
    }

    pub fn active_transactions(&self) -> Vec<Transaction> {
        self.transactions
            .read()
            .values()
            .filter(|tx| tx.status() == TransactionStatus::Active)
            .cloned()
            .collect()
    }

    pub fn transaction_count(&self) -> usize {
        self.transactions.read().len()
    }

    pub fn clear_completed(&self) {
        let mut txs = self.transactions.write();
        txs.retain(|_, tx| {
            matches!(
                tx.status(),
                TransactionStatus::Pending | TransactionStatus::Active
            )
        });
    }
}

impl Default for TransactionManager {
    fn default() -> Self {
        Self::new()
    }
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

    #[test]
    fn test_operation_insert() {
        let op = Operation::insert("users", "user-1", serde_json::json!({"name": "Alice"}));
        assert_eq!(op.op_type, OperationType::Insert);
        assert_eq!(op.collection, "users");
        assert_eq!(op.document_id, "user-1");
    }

    #[test]
    fn test_operation_update() {
        let op = Operation::update("users", "user-1", serde_json::json!({"name": "Bob"}));
        assert_eq!(op.op_type, OperationType::Update);
        assert_eq!(op.collection, "users");
    }

    #[test]
    fn test_operation_delete() {
        let op = Operation::delete("users", "user-1");
        assert_eq!(op.op_type, OperationType::Delete);
        assert!(op.data.is_none());
    }

    #[test]
    fn test_transaction_new() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        assert_eq!(tx.status(), TransactionStatus::Pending);
        assert_eq!(tx.isolation_level(), IsolationLevel::ReadCommitted);
    }

    #[test]
    fn test_transaction_start() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        assert!(tx.start().is_ok());
        assert_eq!(tx.status(), TransactionStatus::Active);
    }

    #[test]
    fn test_transaction_start_twice() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();
        let result = tx.start();
        assert!(result.is_err());
    }

    #[test]
    fn test_transaction_add_operation() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();

        let op = Operation::insert("users", "user-1", serde_json::json!({"name": "Charlie"}));
        let result = tx.add_operation(op);
        assert!(result.is_ok());
        assert_eq!(tx.operation_count(), 1);
    }

    #[test]
    fn test_transaction_add_operation_inactive() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);

        let op = Operation::insert("users", "user-1", serde_json::json!({"name": "Diana"}));
        let result = tx.add_operation(op);
        assert!(result.is_err());
    }

    #[test]
    fn test_transaction_operations() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();

        tx.add_operation(Operation::insert("users", "user-1", serde_json::json!({"name": "Eve"}))).unwrap();
        tx.add_operation(Operation::insert("users", "user-2", serde_json::json!({"name": "Frank"}))).unwrap();

        let ops = tx.operations();
        assert_eq!(ops.len(), 2);
    }

    #[test]
    fn test_transaction_commit() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();

        assert!(tx.commit().is_ok());
        assert_eq!(tx.status(), TransactionStatus::Committed);
    }

    #[test]
    fn test_transaction_commit_inactive() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);

        let result = tx.commit();
        assert!(result.is_err());
    }

    #[test]
    fn test_transaction_rollback() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();

        tx.add_operation(Operation::insert("users", "user-1", serde_json::json!({"name": "Grace"}))).unwrap();
        assert!(tx.rollback().is_ok());
        assert_eq!(tx.status(), TransactionStatus::RolledBack);
        assert_eq!(tx.operation_count(), 0);
    }

    #[test]
    fn test_transaction_rollback_committed() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();
        tx.commit().unwrap();

        let result = tx.rollback();
        assert!(result.is_err());
    }

    #[test]
    fn test_transaction_fail() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        tx.start().unwrap();

        tx.fail();
        assert_eq!(tx.status(), TransactionStatus::Failed);
    }

    #[test]
    fn test_transaction_duration() {
        let tx = Transaction::new(IsolationLevel::ReadCommitted);
        let duration = tx.duration_seconds();
        assert!(duration >= 0);
    }

    #[test]
    fn test_transaction_clone() {
        let tx1 = Transaction::new(IsolationLevel::Serializable);
        tx1.start().unwrap();

        let tx2 = tx1.clone();
        assert_eq!(tx1.id(), tx2.id());
        assert_eq!(tx1.status(), tx2.status());
    }

    #[test]
    fn test_transaction_manager_new() {
        let manager = TransactionManager::new();
        assert_eq!(manager.transaction_count(), 0);
    }

    #[test]
    fn test_transaction_manager_begin() {
        let manager = TransactionManager::new();
        let result = manager.begin(IsolationLevel::ReadCommitted);
        assert!(result.is_ok());
        assert_eq!(manager.transaction_count(), 1);
    }

    #[test]
    fn test_transaction_manager_get_transaction() {
        let manager = TransactionManager::new();
        let tx = manager.begin(IsolationLevel::ReadCommitted).unwrap();
        let tx_id = tx.id().to_string();

        let retrieved = manager.get_transaction(&tx_id);
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_transaction_manager_commit() {
        let manager = TransactionManager::new();
        let tx = manager.begin(IsolationLevel::ReadCommitted).unwrap();
        let tx_id = tx.id().to_string();

        assert!(manager.commit_transaction(&tx_id).is_ok());
        let committed_tx = manager.get_transaction(&tx_id).unwrap();
        assert_eq!(committed_tx.status(), TransactionStatus::Committed);
    }

    #[test]
    fn test_transaction_manager_rollback() {
        let manager = TransactionManager::new();
        let tx = manager.begin(IsolationLevel::ReadCommitted).unwrap();
        let tx_id = tx.id().to_string();

        assert!(manager.rollback_transaction(&tx_id).is_ok());
        let rolled_back_tx = manager.get_transaction(&tx_id).unwrap();
        assert_eq!(rolled_back_tx.status(), TransactionStatus::RolledBack);
    }

    #[test]
    fn test_transaction_manager_active_transactions() {
        let manager = TransactionManager::new();
        manager.begin(IsolationLevel::ReadCommitted).unwrap();
        manager.begin(IsolationLevel::Serializable).unwrap();

        let active = manager.active_transactions();
        assert_eq!(active.len(), 2);
    }

    #[test]
    fn test_transaction_manager_clear_completed() {
        let manager = TransactionManager::new();
        let tx1 = manager.begin(IsolationLevel::ReadCommitted).unwrap();
        let tx1_id = tx1.id().to_string();
        let tx2 = manager.begin(IsolationLevel::Serializable).unwrap();
        let tx2_id = tx2.id().to_string();

        manager.commit_transaction(&tx1_id).unwrap();
        manager.commit_transaction(&tx2_id).unwrap();

        manager.clear_completed();
        assert_eq!(manager.transaction_count(), 0);
    }

    #[test]
    fn test_isolation_level_read_uncommitted() {
        assert_eq!(IsolationLevel::ReadUncommitted, IsolationLevel::ReadUncommitted);
    }

    #[test]
    fn test_isolation_level_read_committed() {
        assert_eq!(IsolationLevel::ReadCommitted, IsolationLevel::ReadCommitted);
    }

    #[test]
    fn test_isolation_level_repeatable_read() {
        assert_eq!(IsolationLevel::RepeatableRead, IsolationLevel::RepeatableRead);
    }

    #[test]
    fn test_isolation_level_serializable() {
        assert_eq!(IsolationLevel::Serializable, IsolationLevel::Serializable);
    }

    #[test]
    fn test_transaction_status_pending() {
        assert_eq!(TransactionStatus::Pending, TransactionStatus::Pending);
    }

    #[test]
    fn test_transaction_status_active() {
        assert_eq!(TransactionStatus::Active, TransactionStatus::Active);
    }

    #[test]
    fn test_transaction_manager_clone() {
        let manager1 = TransactionManager::new();
        manager1.begin(IsolationLevel::ReadCommitted).unwrap();

        let manager2 = manager1.clone();
        assert_eq!(manager2.transaction_count(), 1);
    }

    #[test]
    fn test_operation_id_uniqueness() {
        let op1 = Operation::insert("users", "user-1", serde_json::json!({"name": "Henry"}));
        let op2 = Operation::insert("users", "user-2", serde_json::json!({"name": "Iris"}));
        assert_ne!(op1.id, op2.id);
    }

    #[test]
    fn test_transaction_id_uniqueness() {
        let tx1 = Transaction::new(IsolationLevel::ReadCommitted);
        let tx2 = Transaction::new(IsolationLevel::ReadCommitted);
        assert_ne!(tx1.id(), tx2.id());
    }
}

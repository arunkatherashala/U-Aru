//! Non-destructive modifier stacks with full undo/redo.

pub trait Modifier<T>: Send {
    fn apply(&mut self, state: &mut T);
    fn unapply(&mut self, state: &mut T);
    fn name(&self) -> &str;
}

pub struct ModifierStack<T: Clone> {
    base_state: T,
    modifiers: Vec<Box<dyn Modifier<T>>>,
    undo_stack: Vec<usize>,
    redo_stack: Vec<usize>,
}

impl<T: Clone> ModifierStack<T> {
    pub fn new(base: T) -> Self {
        ModifierStack {
            base_state: base,
            modifiers: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn push(&mut self, modifier: Box<dyn Modifier<T>>) -> Result<(), String> {
        self.modifiers.push(modifier);
        self.undo_stack.push(self.modifiers.len() - 1);
        self.redo_stack.clear();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), String> {
        if let Some(idx) = self.undo_stack.pop() {
            self.redo_stack.push(idx);
            Ok(())
        } else {
            Err("nothing to undo".into())
        }
    }

    pub fn redo(&mut self) -> Result<(), String> {
        if let Some(idx) = self.redo_stack.pop() {
            self.undo_stack.push(idx);
            Ok(())
        } else {
            Err("nothing to redo".into())
        }
    }

    pub fn undo_all(&mut self) {
        while self.undo().is_ok() {}
    }

    pub fn redo_all(&mut self) {
        while self.redo().is_ok() {}
    }

    pub fn evaluate(&mut self) -> Result<T, String> {
        let mut state = self.base_state.clone();
        for &idx in &self.undo_stack {
            if idx < self.modifiers.len() {
                self.modifiers[idx].apply(&mut state);
            }
        }
        Ok(state)
    }

    pub fn base_state(&self) -> &T {
        &self.base_state
    }

    pub fn depth(&self) -> usize {
        self.undo_stack.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Increment(i32);
    impl Modifier<i32> for Increment {
        fn apply(&mut self, state: &mut i32) { *state += self.0; }
        fn unapply(&mut self, state: &mut i32) { *state -= self.0; }
        fn name(&self) -> &str { "Increment" }
    }

    #[test]
    fn test_basic() {
        let mut stack = ModifierStack::new(0);
        stack.push(Box::new(Increment(10))).unwrap();
        assert_eq!(stack.evaluate().unwrap(), 10);
        stack.undo().unwrap();
        assert_eq!(stack.evaluate().unwrap(), 0);
    }
}

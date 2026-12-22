use std::ops::{Deref, DerefMut};

use tine_types::types::TypeId;

use crate::TypeChecker;

pub struct ThisGuard<'tc> {
    old_this: Option<TypeId>,
    pub tc: &'tc mut TypeChecker,
}
impl Drop for ThisGuard<'_> {
    fn drop(&mut self) {
        self.tc.this = self.old_this;
    }
}
impl Deref for ThisGuard<'_> {
    type Target = TypeChecker;
    fn deref(&self) -> &Self::Target {
        &self.tc
    }
}
impl DerefMut for ThisGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tc
    }
}

impl TypeChecker {
    pub fn with_this(&mut self, this: TypeId) -> ThisGuard<'_> {
        let old_this = self.this;
        self.this = Some(this);
        ThisGuard { old_this, tc: self }
    }

    /// Return the current context's `self`/`this` type.
    ///
    /// Return `Some(...)` only if currently in the context of a type
    /// definition or implementation.
    pub(crate) fn this(&self) -> Option<TypeId> {
        self.this
    }
}

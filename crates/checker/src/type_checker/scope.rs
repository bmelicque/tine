use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
};

use tine_symbols::symbols::SymbolId;

use crate::TypeChecker;

#[derive(Clone, Debug, Default)]
pub struct Scope {
    bindings: HashMap<String, SymbolId>,
}

impl Scope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lookup(&self, name: &str) -> Option<SymbolId> {
        self.bindings.get(name).cloned()
    }

    pub fn bind(&mut self, name: String, id: SymbolId) {
        self.bindings.insert(name, id);
    }

    pub fn has(&self, name: &str) -> bool {
        self.bindings.contains_key(name)
    }

    pub fn as_bindings(self) -> HashMap<String, SymbolId> {
        self.bindings
    }
}

pub struct ScopeGuard<'tc> {
    tc: &'tc mut TypeChecker,
}
impl<'tc> ScopeGuard<'tc> {
    pub fn new(tc: &'tc mut TypeChecker) -> Self {
        Self { tc }
    }
}
impl Drop for ScopeGuard<'_> {
    fn drop(&mut self) {
        self.tc.drop_scope();
    }
}
impl Deref for ScopeGuard<'_> {
    type Target = TypeChecker;
    fn deref(&self) -> &Self::Target {
        self.tc
    }
}
impl DerefMut for ScopeGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.tc
    }
}

pub struct InternalsOnlyGuard<'tc> {
    scopes: Vec<Scope>,
    tc: &'tc mut TypeChecker,
}
impl<'tc> InternalsOnlyGuard<'tc> {
    pub fn new(tc: &'tc mut TypeChecker) -> Self {
        let scopes = tc.scopes.split_off(1);
        Self { tc, scopes }
    }
}
impl Drop for InternalsOnlyGuard<'_> {
    fn drop(&mut self) {
        self.tc.scopes.append(&mut self.scopes);
    }
}
impl Deref for InternalsOnlyGuard<'_> {
    type Target = TypeChecker;
    fn deref(&self) -> &Self::Target {
        self.tc
    }
}
impl DerefMut for InternalsOnlyGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.tc
    }
}

impl TypeChecker {
    pub fn current_scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    pub fn with_local_scope(&mut self) -> ScopeGuard<'_> {
        self.scopes.push(Scope::new());
        ScopeGuard { tc: self }
    }

    pub(super) fn drop_scope(&mut self) -> Scope {
        let scope = self.scopes.pop().unwrap();
        for (_, &id) in &scope.bindings {
            self.infer_symbol_type(id);
        }
        scope
    }

    pub fn with_internals_only(&mut self) -> InternalsOnlyGuard<'_> {
        InternalsOnlyGuard::new(self)
    }
}

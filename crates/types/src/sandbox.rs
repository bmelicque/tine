use std::ops::{Deref, DerefMut};

use crate::store::{ConstraintInfo, TypeStore};

pub struct TypesSandbox<'types> {
    old_arena_size: usize,
    types: &'types mut TypeStore,
}

impl TypesSandbox<'_> {
    pub fn to_constraints(self) -> Vec<ConstraintInfo> {
        let start = self.old_arena_size as u32;
        self.resolved_placeholders
            .iter()
            .filter(|(placeholder, id)| placeholder.id >= start || **id >= start)
            .filter_map(|(placeholder, id)| {
                Some((self.placeholder_constraints.get(placeholder)?, id))
            })
            .map(|(constraints, id)| ConstraintInfo {
                resolved_type: *id,
                constraints: constraints
                    .iter()
                    .filter(|c| **c >= start)
                    .copied()
                    .collect(),
            })
            .collect()
    }
}

impl Drop for TypesSandbox<'_> {
    fn drop(&mut self) {
        let len = self.old_arena_size as u32;
        self.types.arena.truncate(len as usize);
        self.types.lookup.retain(|_, v| *v < len);
        self.types.aliases.retain(|(id, _)| *id < len);
        self.types.resolved_placeholders.retain(|_, v| *v < len);

        self.types.placeholder_constraints.retain(|p, constraints| {
            constraints.retain(|t| *t < len);
            p.id < len && !constraints.is_empty()
        });
    }
}

impl Deref for TypesSandbox<'_> {
    type Target = TypeStore;
    fn deref(&self) -> &Self::Target {
        &self.types
    }
}

impl DerefMut for TypesSandbox<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.types
    }
}

impl TypeStore {
    /// Create a sandbox.
    ///
    /// All types created in this sandbox will be deleted when the sandbox is
    /// dropped.
    ///
    /// No types created here should survive the sandbox!
    pub fn sandbox(&mut self) -> TypesSandbox<'_> {
        TypesSandbox {
            old_arena_size: self.arena.len(),
            types: self,
        }
    }
}

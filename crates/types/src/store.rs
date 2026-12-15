use std::collections::{HashMap, HashSet};

use crate::{
    display::display_type,
    types::{Placeholder, Type, TypeId, TypeParam},
};

#[derive(Debug, Clone)]
pub struct ConstraintInfo {
    /// Resolved type for this placeholder
    pub resolved_type: TypeId,
    /// Traits (constraints) this type must implement
    pub constraints: HashSet<TypeId>,
}

#[derive(Debug, Default, Clone)]
pub struct TypeStore {
    pub(crate) arena: Vec<Type>,
    pub(crate) lookup: HashMap<Type, TypeId>,
    pub(crate) aliases: Vec<(TypeId, String)>,
    pub(crate) well_known: HashMap<String, TypeId>,

    pub(crate) resolved_placeholders: HashMap<Placeholder, TypeId>,
    pub(crate) placeholder_constraints: HashMap<Placeholder, HashSet<TypeId>>,
}

impl TypeStore {
    pub const UNKNOWN: TypeId = 0;
    pub const UNIT: TypeId = 1;
    pub const BOOLEAN: TypeId = 2;
    pub const STRING: TypeId = 3;
    pub const INTEGER: TypeId = 4;
    pub const FLOAT: TypeId = 5;
    pub const ELEMENT: TypeId = 6;

    pub fn new() -> Self {
        let mut store = Self::default();
        store.add(Type::Unknown);
        store.add(Type::Unit);
        store.add(Type::Boolean);
        store.add(Type::String);
        store.add(Type::Integer);
        store.add(Type::Float);
        store.add_wellknown();
        store
    }

    pub fn get_next_id(&self) -> TypeId {
        self.arena.len() as TypeId
    }
    pub fn add(&mut self, ty: impl Into<Type>) -> TypeId {
        let ty = ty.into();
        match self.lookup.get(&ty) {
            Some(id) => *id,
            None => {
                let id = self.arena.len() as TypeId;
                self.arena.push(ty.clone());
                self.lookup.insert(ty, id);
                id
            }
        }
    }
    pub fn add_unique(&mut self, ty: impl Into<Type>) -> TypeId {
        let ty = ty.into();
        let ty = match ty {
            Type::Struct(mut st) => {
                st.id = self.get_next_id();
                Type::Struct(st)
            }
            Type::Enum(mut e) => {
                e.id = self.get_next_id();
                Type::Enum(e)
            }
            Type::Param(mut p) => {
                p.id = self.get_next_id();
                Type::Param(p)
            }
            Type::Placeholder(mut p) => {
                p.id = self.get_next_id();
                Type::Placeholder(p)
            }
            ty => ty,
        };
        self.arena.push(ty);
        (self.arena.len() - 1) as TypeId
    }
    pub fn add_param(&mut self, name: String, constraints: Option<Vec<TypeId>>) -> TypeParam {
        let id = self.add_unique(Type::Param(TypeParam {
            name: name.clone(),
            id: u32::default(),
            constraints: constraints.clone(),
        }));
        TypeParam {
            name,
            id,
            constraints,
        }
    }
    pub fn add_new_placeholder(&mut self, constraints: Option<Vec<TypeId>>) -> TypeId {
        let id = self.add_unique(Type::Placeholder(Placeholder::default()));
        if let Some(constraints) = constraints {
            self.add_placeholder_constraints(Placeholder { id }, constraints);
        }
        id
    }

    pub fn add_placeholder_constraints(
        &mut self,
        placeholder: Placeholder,
        constraints: Vec<TypeId>,
    ) {
        let entry = self.placeholder_constraints.entry(placeholder).or_default();
        entry.extend(constraints);
    }
    pub fn add_alias(&mut self, ty: TypeId, name: String) {
        self.aliases.push((ty, name));
    }

    /// Overwrites the given target type with the provided one.
    ///
    /// This should be used only for replacing "placeholder" type params that
    /// have been used for building a self-referencing type.
    pub fn overwrite<T>(&mut self, at: TypeId, new: T)
    where
        T: Into<Type>,
    {
        let mut new = new.into();
        match &mut new {
            Type::Struct(t) => t.id = at,
            Type::Enum(t) => t.id = at,
            _ => {}
        }
        self.arena[at as usize] = new;
    }

    pub fn get(&self, id: TypeId) -> &Type {
        &self.arena[id as usize]
    }
    pub fn get_alias(&self, id: TypeId) -> Option<&String> {
        self.aliases.iter().find(|(i, _)| *i == id).map(|(_, a)| a)
    }

    pub fn find_id(&self, ty: &Type) -> Option<TypeId> {
        self.lookup.get(ty).copied()
    }

    pub fn has_property(&self, host: TypeId, property_name: &str) -> bool {
        match &self.arena[host as usize] {
            Type::Struct(st) => st
                .fields
                .iter()
                .find(|f| f.name == *property_name)
                .is_some(),
            _ => false,
        }
    }

    pub fn display(&self, ty: TypeId) -> String {
        display_type(self, ty)
    }

    /// Return constraints to check for each resolved placeholder.
    pub fn get_constraints(&self) -> Vec<ConstraintInfo> {
        self.resolved_placeholders
            .iter()
            .filter_map(|(placeholder, id)| {
                Some((self.placeholder_constraints.get(placeholder)?, id))
            })
            .map(|(constraints, id)| ConstraintInfo {
                resolved_type: *id,
                constraints: constraints.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::*;

    #[test]
    fn test_typestore_initialization() {
        let store = TypeStore::new();
        assert_eq!(store.get(TypeStore::UNKNOWN), &Type::Unknown);
        assert_eq!(store.get(TypeStore::UNIT), &Type::Unit);
        assert_eq!(store.get(TypeStore::BOOLEAN), &Type::Boolean);
        assert_eq!(store.get(TypeStore::STRING), &Type::String);
        assert_eq!(store.get(TypeStore::INTEGER), &Type::Integer);
        assert_eq!(store.get(TypeStore::FLOAT), &Type::Float);
    }

    #[test]
    fn test_has_property_field() {
        let mut store = TypeStore::new();
        let struct_type = Type::Struct(StructType {
            id: store.get_next_id(),
            params: vec![],
            fields: vec![StructField {
                name: "name".to_string(),
                def: TypeStore::STRING,
            }],
        });
        let struct_id = store.add(struct_type);

        assert!(store.has_property(struct_id, "name"));
        assert!(!store.has_property(struct_id, "nonexistent"));
    }

    #[test]
    fn test_display_type_primitives() {
        let store = TypeStore::new();
        assert_eq!(display_type(&store, TypeStore::INTEGER), "int");
        assert_eq!(display_type(&store, TypeStore::STRING), "str");
        assert_eq!(display_type(&store, TypeStore::BOOLEAN), "bool");
        assert_eq!(display_type(&store, TypeStore::UNIT), "()");
    }

    #[test]
    fn test_display_type_function() {
        let mut store = TypeStore::new();
        let fn_type = Type::Function(FunctionType {
            type_params: vec![],
            params: vec![TypeStore::STRING, TypeStore::INTEGER],
            return_type: TypeStore::BOOLEAN,
        });
        let fn_id = store.add(fn_type);
        assert_eq!(display_type(&store, fn_id), "fn(str, int) -> bool");
    }

    #[test]
    fn test_add_alias() {
        let mut store = TypeStore::new();
        store.add_alias(TypeStore::INTEGER, "MyNumber".to_string());
        assert_eq!(display_type(&store, TypeStore::INTEGER), "MyNumber");
    }

    #[test]
    fn test_add_param() {
        let mut store = TypeStore::new();
        let name = "Test".to_string();
        let eq_trait = store.well_known("Eq");
        let constraints = Some(vec![eq_trait]);
        let param = store.add_param(name.clone(), constraints.clone());
        assert_eq!(Type::Param(param.clone()), store.get(param.id).clone());
        assert_eq!(param.name, name);
        assert_eq!(param.constraints, constraints);
    }
}

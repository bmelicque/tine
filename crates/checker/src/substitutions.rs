use std::collections::HashMap;

use tine_common::{diagnostics::DiagnosticKind, locations::Location};
use tine_types::{display::display_type, store::TypeStore, types::*};

use crate::TypeChecker;

pub type SubstitutionTable = HashMap<TypeParam, TypeId>;
impl From<Substitutions> for SubstitutionTable {
    fn from(value: Substitutions) -> Self {
        value.table
    }
}
impl From<&Substitutions> for SubstitutionTable {
    fn from(value: &Substitutions) -> Self {
        value.table.clone()
    }
}

#[derive(Debug, Default, Clone)]
pub struct Substitutions {
    table: SubstitutionTable,
    mismatched_pairs: Vec<(TypeId, TypeId)>,
}
impl From<SubstitutionTable> for Substitutions {
    fn from(table: SubstitutionTable) -> Self {
        Self {
            table,
            ..Default::default()
        }
    }
}

impl Substitutions {
    pub fn new() -> Self {
        Self {
            table: HashMap::new(),
            mismatched_pairs: Vec::new(),
        }
    }

    pub fn with_initial(params: &[TypeParam], args: &[TypeId]) -> Self {
        let mut sub = Self::new();
        sub.table = params
            .iter()
            .zip(args)
            .map(|(p, a)| (p.clone(), *a))
            .collect();
        sub
    }

    pub fn table(&self) -> &SubstitutionTable {
        &self.table
    }

    /// Find all the substitutions that would make the given generic equal to
    /// the given concrete type.
    pub fn unify(
        &mut self,
        tc: &mut TypeChecker,
        generic: TypeId,
        concrete: TypeId,
        loc: Location,
    ) {
        let g = tc.types.get(generic).clone();
        let c = tc.types.get(concrete).clone();
        use Type::*;
        match (g, c) {
            (Param(p), _) => self.unify_param_with_type(tc, p, concrete),
            (Ref(type_ref), _) => self.unify_ref_with_type(tc, generic, type_ref, concrete, loc),
            (_, Ref(type_ref)) => self.unify_type_with_ref(tc, generic, concrete, type_ref, loc),
            // TODO: (type, param)
            (Function(e), Function(a)) => {
                if e.params.len() != a.params.len() {
                    self.mismatched_pairs.push((generic, concrete));
                    return;
                }
                for (e, a) in e.params.iter().zip(a.params.iter()) {
                    self.unify(tc, *e, *a, loc);
                }
                self.unify(tc, e.return_type, a.return_type, loc);
            }
            (Listener(e), Listener(a)) => {
                self.unify(tc, e.inner, a.inner, loc);
            }
            (Signal(e), Signal(a)) => {
                self.unify(tc, e.inner, a.inner, loc);
            }
            (Tuple(e), Tuple(a)) => {
                if e.elements.len() != a.elements.len() {
                    self.mismatched_pairs.push((generic, concrete));
                }
                for (e, a) in e.elements.iter().zip(a.elements.iter()) {
                    self.unify(tc, *e, *a, loc);
                }
            }
            _ => {
                if !tc.can_be_coerced_into(concrete, generic, true) {
                    self.push_mismatched(generic, concrete);
                }
            }
        }
    }

    fn unify_param_with_type(&mut self, tc: &mut TypeChecker, param: TypeParam, type_: TypeId) {
        match self.table.get(&param) {
            Some(&p) => {
                if !tc.can_be_coerced_into(type_, p, true) {
                    self.push_mismatched(p, type_);
                }
            }
            None => match tc.resolve(type_) {
                Type::Param(_) => {}
                _ => {
                    self.table.insert(param.clone(), type_);
                }
            },
        };
    }

    fn unify_ref_with_type(
        &mut self,
        tc: &mut TypeChecker,
        generic_id: TypeId,
        generic: TypeRef,
        concrete_id: TypeId,
        loc: Location,
    ) {
        if !tc.can_be_coerced_into(concrete_id, generic_id, true) {
            self.push_mismatched(generic_id, concrete_id);
            return;
        }

        let Type::Ref(concrete) = tc.resolve(concrete_id) else {
            return;
        };

        if concrete.inner != generic.inner {
            // getting here when comparing different traits, or a trait with a
            // concrete type
            return;
        }

        if concrete.args.len() != generic.args.len() {
            self.push_mismatched(generic_id, concrete_id);
            return;
        }
        for (a, b) in generic.args.into_iter().zip(concrete.args) {
            self.unify(tc, a, b, loc);
        }
    }

    fn unify_type_with_ref(
        &mut self,
        tc: &mut TypeChecker,
        generic_id: TypeId,
        concrete_id: TypeId,
        concrete: TypeRef,
        loc: Location,
    ) {
        if !tc.can_be_coerced_into(concrete_id, generic_id, true) {
            self.push_mismatched(generic_id, concrete_id);
            return;
        }
        let generic = tc.resolve(generic_id);
        let params = generic.as_params().unwrap_or(&[]);
        let args = concrete.args;
        if params.len() != args.len() {
            self.push_mismatched(generic_id, concrete_id);
            return;
        }
        for (p, a) in params.iter().zip(args) {
            self.unify(tc, p.id, a, loc);
        }
    }

    /// Apply current substitutions to a type (if generic)
    pub fn apply(&self, store: &mut TypeStore, to: TypeId) -> TypeId {
        use Type::*;
        match store.get(to).clone() {
            Boolean => to,
            Enum(e) => {
                let args = self.resolve_params(&e.params);
                if args.is_empty() {
                    e.id
                } else {
                    store.add(TypeRef { inner: e.id, args })
                }
            }
            Float => to,
            Function(mut f) => {
                f.type_params.retain(|p| !self.table.contains_key(p));
                f.params = f.params.into_iter().map(|p| self.apply(store, p)).collect();
                f.return_type = self.apply(store, f.return_type);
                store.add(f)
            }
            Generic(g) => {
                let args = self.resolve_params(&g.params);
                store.add(TypeRef { inner: to, args })
            }
            Integer => to,
            Listener(mut l) => {
                l.inner = self.apply(store, l.inner);
                store.add(l)
            }
            Param(p) => *self.table.get(&p).unwrap_or(&to),
            Placeholder(_) => to,
            Ref(mut r) => {
                r.args = r.args.into_iter().map(|a| self.apply(store, a)).collect();
                store.add(r)
            }
            SelfType => to,
            Signal(mut s) => {
                s.inner = self.apply(store, s.inner);
                store.add(s)
            }
            String => to,
            Struct(s) => {
                let args = self.resolve_params(&s.params);
                if args.is_empty() {
                    s.id
                } else {
                    store.add(TypeRef { inner: s.id, args })
                }
            }
            Trait(t) => {
                let args = self.resolve_params(&t.params);
                if args.is_empty() {
                    to
                } else {
                    store.add(TypeRef { inner: to, args })
                }
            }
            Tuple(mut t) => {
                t.elements = t
                    .elements
                    .into_iter()
                    .map(|e| self.apply(store, e))
                    .collect();
                store.add(t)
            }
            Unit => to,
            Unknown => to,
        }
    }
    fn resolve_params(&self, params: &[TypeParam]) -> Vec<TypeId> {
        params
            .iter()
            .map_while(|p| self.table.get(p))
            .cloned()
            .collect()
    }

    fn push_mismatched(&mut self, left: TypeId, right: TypeId) {
        self.mismatched_pairs.push((left, right));
    }

    pub fn produce_diagnostics(&self, store: &TypeStore) -> Vec<DiagnosticKind> {
        self.mismatched_pairs
            .clone()
            .into_iter()
            .map(|(l, r)| DiagnosticKind::MismatchedTypes {
                left_name: display_type(store, l),
                right_name: display_type(store, r),
            })
            .collect()
    }
}

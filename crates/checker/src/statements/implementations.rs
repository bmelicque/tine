use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
};

use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Location};
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::{store::TypeStore, types};

use crate::{
    substitutions::{SubstitutionTable, Substitutions},
    type_checker::{Scope, ScopeGuard},
    utils::return_last,
    TypeChecker,
};

pub struct MethodSignature<'method> {
    pub docs: &'method Option<ast::Docs>,
    pub public: bool,
    pub static_: bool,
    pub mut_: bool,
    pub name: &'method Option<ast::Identifier>,
    pub type_params: &'method Option<Vec<ast::Identifier>>,
    pub params: &'method Option<ast::FunctionParams>,
    pub return_type: &'method Option<ast::Type>,
}
impl<'a> From<&'a ast::MethodDefinition> for MethodSignature<'a> {
    fn from(node: &'a ast::MethodDefinition) -> Self {
        Self {
            docs: &node.docs,
            public: node.public,
            static_: node.static_,
            mut_: node.mut_,
            name: &node.name,
            type_params: &node.type_params,
            params: &node.params,
            return_type: &node.return_type,
        }
    }
}
impl<'a> From<&'a ast::TraitMethod> for MethodSignature<'a> {
    fn from(node: &'a ast::TraitMethod) -> Self {
        Self {
            docs: &None,
            public: true,
            static_: false,
            mut_: false,
            name: &node.name,
            type_params: &node.type_params,
            params: &node.params,
            return_type: &node.return_annotation,
        }
    }
}

#[derive(Clone, Copy)]
pub struct PtrKey<T: ?Sized>(*const T);
impl<T: ?Sized> Hash for PtrKey<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}
impl<T: ?Sized> PartialEq for PtrKey<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}
impl<T: ?Sized> Eq for PtrKey<T> {}
pub type MethodMap = HashMap<PtrKey<ast::MethodDefinition>, MethodSymbolId>;

impl TypeChecker {
    pub(super) fn visit_implementation(&mut self, node: ast::Implementation) -> Vec<ir::Statement> {
        let mut self_ = self.with_local_scope();
        self_.visit_param_binders(node.param_binders);
        let Some((host, actual_type)) = self_.visit_impl_host(node.implemented_type) else {
            return vec![];
        };
        let mut self_ = self_.with_this(actual_type);

        let substitutions = self_.get_host_substitutions(host, actual_type);

        let Some(body) = node.body else {
            return vec![];
        };

        let methods = self_.infer_method_symbols(&body.items, host, substitutions.table());
        self_
            .symbol_methods_mut(host)
            .extend(methods.values().copied());

        self_
            .visit_methods(&body.items, methods)
            .into_iter()
            .map(Into::into)
            .collect()
    }

    fn visit_param_binders(&mut self, binders: Option<Vec<ast::ParamBinder>>) {
        let Some(binders) = binders else {
            return;
        };

        for binder in binders {
            self.visit_param_binder(binder)
        }
    }

    fn visit_param_binder(&mut self, binder: ast::ParamBinder) {
        self.check_duplicate_identifier(&binder.param);
        let name = binder.param.as_str().to_string();
        let constraints = self.visit_binder_constraints(binder.constraints);
        self.add_constrained_type_param(name, constraints);
    }

    fn visit_binder_constraints(
        &mut self,
        constraints: Option<Vec<ast::Identifier>>,
    ) -> Option<Vec<types::TypeId>> {
        constraints?
            .into_iter()
            .filter_map(|c| self.visit_binder_constraint(c))
            .collect::<Vec<_>>()
            .into()
    }

    fn visit_binder_constraint(&mut self, constraint: ast::Identifier) -> Option<types::TypeId> {
        let loc = constraint.loc;
        let type_ = self.visit_named_type(constraint.into());
        let (unwrapped, _) = self.unwrap_type(type_);
        match self.resolve(unwrapped) {
            types::Type::Trait(_) => Some(type_),
            types::Type::Unknown => None,
            _ => {
                let kind = DiagnosticKind::ExpectedTrait;
                self.error(kind, loc);
                None
            }
        }
    }

    /// Visit the ast node representing the implementation's host.
    ///
    /// Returns (its location, its corresponding type symbol, its type id).
    ///
    /// Note that the type id could be different from the one present in the
    /// symbol because of type arguments.
    fn visit_impl_host(
        &mut self,
        host: Option<ast::NamedType>,
    ) -> Option<(TypeSymbolId, types::TypeId)> {
        let host = host?;
        let loc = host.loc;

        let Some(symbol) = self.get_symbol_id(host.name.as_str()) else {
            let name = host.name.text;
            self.error(DiagnosticKind::CannotFindName { name }, loc);
            return None;
        };
        let Some(symbol) = symbol.as_type_symbol_id() else {
            self.error(DiagnosticKind::ExpectedTypeGotValue, loc);
            return None;
        };

        let receiver_type = self.visit_named_type(host);

        if let Err(kind) = self.check_host_concreteness(receiver_type) {
            self.error(kind, loc);
        }

        Some((symbol, receiver_type))
    }
    fn check_host_concreteness(
        &mut self,
        receiver_type: types::TypeId,
    ) -> Result<(), DiagnosticKind> {
        let (_, subs) = self.unwrap_type(receiver_type);
        let subs = subs.table();
        let has_concrete = subs.iter().any(|(_, &ty)| !self.is_param_like(ty));
        let has_param_like = subs.iter().any(|(_, &ty)| self.is_param_like(ty));
        if has_concrete && has_param_like {
            Err(DiagnosticKind::MixedConcreteAndGenericTypeArgs)
        } else {
            Ok(())
        }
    }

    /// If the actual type is a concrete instance of the host's symbol type,
    /// returns the needed type substitutions.
    fn get_host_substitutions(
        &self,
        host: TypeSymbolId,
        actual_type: types::TypeId,
    ) -> Substitutions {
        let owner_type = self.symbol_type(host);
        let type_params = owner_type.as_params().unwrap_or(&[]);
        let type_args = match self.resolve(actual_type) {
            types::Type::Ref(r) => r.args,
            _ => vec![],
        };
        Substitutions::with_initial(type_params, &type_args)
    }

    pub fn infer_method_symbols(
        &mut self,
        nodes: &[ast::MethodDefinition],
        owner: TypeSymbolId,
        owner_args: &SubstitutionTable,
    ) -> MethodMap {
        nodes
            .into_iter()
            .filter_map(|i| Some((PtrKey(i), self.infer_method_symbol(i, owner, owner_args)?)))
            .collect()
    }

    pub fn infer_method_symbol<'a, I>(
        &mut self,
        node: I,
        owner: TypeSymbolId,
        owner_args: &SubstitutionTable,
    ) -> Option<MethodSymbolId>
    where
        I: Into<MethodSignature<'a>>,
    {
        let node = node.into();
        let ident = node.name.as_ref()?;
        let name = ident.as_str().to_string();
        let receiver = if node.static_ {
            MethodReceiverKind::Static
        } else if node.mut_ {
            MethodReceiverKind::Mutable
        } else {
            MethodReceiverKind::Immutable
        };
        let type_params = node
            .type_params
            .iter()
            .flatten()
            .map(|p| self.add_type_param(p.as_str().into()))
            .collect();
        let (param_names, param_types) = node
            .params
            .iter()
            .map(|p| p.params.iter())
            .flatten()
            .map(|p| self.infer_method_param(p))
            .unzip();
        let return_type = self.infer_method_return_type(node.return_type);
        let ty = self.intern(types::FunctionType {
            type_params,
            params: param_types,
            return_type,
        });

        self.check_method_duplication(&name, owner, owner_args, ident.loc);

        Some(self.insert(MethodSymbol {
            name,
            public: node.public,
            owner,
            owner_args: owner_args.clone(),
            receiver,
            param_names,
            ty,
            docs: node.docs.as_ref().map(|d| d.text.clone()),
            defined_at: ident.loc,
            ..Default::default()
        }))
    }
    fn infer_method_param(&mut self, param: &ast::FunctionParam) -> (String, types::TypeId) {
        let name = param.name.as_ref().map_or("", |n| n.as_str()).to_string();
        let ty = param
            .type_annotation
            .as_ref()
            .map_or(TypeStore::UNKNOWN, |t| self.visit_type(t.clone()));
        (name, ty)
    }
    fn infer_method_return_type(&mut self, return_type: &Option<ast::Type>) -> types::TypeId {
        return_type
            .as_ref()
            .map_or(TypeStore::UNIT, |t| self.visit_type(t.clone()))
    }

    fn check_method_duplication(
        &mut self,
        name: &str,
        owner: TypeSymbolId,
        owner_args: &SubstitutionTable,
        loc: Location,
    ) {
        let candidates = self
            .symbols
            .iter::<MethodSymbolId>()
            .filter(|m| m.name == name && m.owner == owner)
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            return;
        }

        let duplicated_signature = candidates
            .iter()
            .find(|m| &m.owner_args == owner_args)
            .is_some();
        if duplicated_signature {
            let name = name.to_string();
            let kind = DiagnosticKind::DuplicateMethodName { name };
            self.error(kind, loc);
            return;
        }

        let generic_exists = candidates
            .iter()
            .any(|c| self.has_constrained_params(&c.owner_args));
        let generic_overlap = generic_exists && self.has_constrained_params(owner_args);
        if generic_overlap {
            let name = name.to_string();
            let kind = DiagnosticKind::DuplicateMethodGeneric { name };
            self.error(kind, loc);
            return;
        }
    }
    fn has_constrained_params(&self, table: &SubstitutionTable) -> bool {
        table.iter().any(|(_, &t)| self.is_param_like(t))
    }
    fn is_param_like(&self, type_id: types::TypeId) -> bool {
        use types::Type::*;
        let (type_id, _) = self.unwrap_type(type_id);
        let type_ = self.resolve(type_id);
        matches!(type_, Param(_) | Placeholder(_) | Trait(_))
    }

    pub fn visit_methods(
        &mut self,
        nodes: &[ast::MethodDefinition],
        methods: MethodMap,
    ) -> Vec<ir::MethodDefinition> {
        nodes
            .into_iter()
            .filter_map(|item| self.visit_method(item.clone(), *methods.get(&PtrKey(item))?))
            .map(Into::into)
            .collect()
    }

    pub fn visit_method(
        &mut self,
        node: ast::MethodDefinition,
        symbol_id: MethodSymbolId,
    ) -> Option<ir::MethodDefinition> {
        let mut self_ = self.with_this_mutability(node.mut_);
        let mut self_ = self_.with_local_scope();
        let symbol = self_.symbols.get(symbol_id);
        let ty_id = symbol.ty;
        let ty = self_
            .resolve(symbol.ty)
            .as_function()
            .expect("this should be a function!!")
            .clone();

        self_.handle_method_type_params(&ty.type_params, node.type_params);
        let params = self_.handle_method_params(&ty.params, node.params);
        let body = self_.handle_method_body(node.body, ty.return_type);

        Some(ir::MethodDefinition {
            ty: ty_id,
            loc: node.loc,
            mutating: node.mut_,
            name: (node.name?.loc, symbol_id),
            params,
            body: body?,
        })
    }

    fn handle_method_type_params(
        &mut self,
        types: &Vec<types::TypeParam>,
        nodes: Option<Vec<ast::Identifier>>,
    ) {
        types
            .into_iter()
            .zip(nodes.unwrap_or(vec![]))
            .for_each(|(ty, node)| {
                self.insert::<TypeAliasSymbolId>(TypeAliasSymbol {
                    name: ty.name.clone(),
                    ty: ty.id,
                    defined_at: node.loc,
                    ..Default::default()
                });
            });
    }

    fn handle_method_params(
        &mut self,
        types: &[types::TypeId],
        nodes: Option<ast::FunctionParams>,
    ) -> Vec<(Location, VariableSymbolId)> {
        let nodes = nodes.into_iter().map(|p| p.params).flatten();
        nodes
            .zip(types)
            .filter_map(|(n, &ty)| {
                let name = n.name?;
                let sym = self.insert(VariableSymbol {
                    name: name.as_str().into(),
                    ty,
                    defined_at: name.loc,
                    ..Default::default()
                });
                Some((n.loc, sym))
            })
            .collect()
    }

    fn handle_method_body(
        &mut self,
        node: Option<Box<ast::Expression>>,
        expected_return: types::TypeId,
    ) -> Option<ir::Block> {
        let mut body: ir::Block = self.visit_expression(*node?)?.into();
        self.check_function_body_type(&body, expected_return);
        return_last(&mut body);
        Some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_no_return_type() {
        let mut checker = TypeChecker::new();
        let node = ast::MethodDefinition {
            return_type: None,
            ..Default::default()
        };
        let ty = checker.infer_method_return_type(&node.return_type);
        assert_eq!(ty, TypeStore::UNIT);
    }

    #[test]
    fn infer_return_type() {
        let mut checker = TypeChecker::new();
        let node = ast::MethodDefinition {
            return_type: Some(ast::Type::Named(
                ast::Identifier::new("int".into(), Location::dummy()).into(),
            )),
            ..Default::default()
        };
        let ty = checker.infer_method_return_type(&node.return_type);
        assert_eq!(ty, TypeStore::INTEGER);
    }
}

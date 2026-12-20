use std::vec;

use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir::{self as ir, Typed};
use tine_symbols::{get_type_symbol_id, symbols::*};
use tine_types::types::*;

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{ident_from_str, member_chain, rest},
    CodeGenerator,
};

impl CodeGenerator<'_, '_> {
    pub fn handle_bound_expression(
        &mut self,
        value: ir::Expression,
        expected_type: TypeId,
    ) -> ExpressionResult {
        let type_symbol = get_type_symbol_id(&self.symbols, self.types, value.ty());
        if let Some(caster) = type_symbol.and_then(|s| self.wellknown.type_casts.get(&s)) {
            return caster(self, value, expected_type);
        }
        let got_type = value.ty();
        let expr = self.handle_expression(value);

        if self.should_enclose(got_type) {
            expr.map(|e| self.bind_function(e, got_type, expected_type))
        } else {
            expr
        }
    }

    fn should_enclose(&self, type_: TypeId) -> bool {
        match self.resolve(type_) {
            Type::Function(_) => true,
            Type::Ref(r) => self.should_enclose(r.target),
            _ => false,
        }
    }

    fn bind_function(&mut self, expr: swc::Expr, got: TypeId, expected: TypeId) -> swc::Expr {
        let mut args = self.all_type_args(got);
        let expected_args = self.all_type_args(expected);
        args.truncate(args.len() - expected_args.len());

        if args.is_empty() && !expr.is_member() {
            return expr;
        }

        let mut args = args
            .into_iter()
            .map(|arg| self.handle_type_arg(arg).into())
            .collect::<Vec<_>>();
        args.push(swc::ExprOrSpread {
            spread: Some(DUMMY_SP),
            expr: Box::new(ident_from_str("$$").into()),
        });

        let body = swc::CallExpr {
            callee: swc::Callee::Expr(Box::new(expr)),
            args,
            ..Default::default()
        };

        swc::Expr::Arrow(swc::ArrowExpr {
            params: vec![swc::Pat::Rest(rest("$$"))],
            body: Box::new(body.into()),
            ..Default::default()
        })
    }

    fn handle_type_arg(&mut self, arg: (TypeParam, TypeId)) -> swc::Expr {
        let constraints = match arg.0.constraints {
            Some(c) if c.len() > 0 => c,
            _ => return swc::Null { span: DUMMY_SP }.into(),
        };

        let type_symbol = self
            .resolve_type_symbol(arg.1)
            .expect("expected to find a type symbol for this");
        let constructor = self.make_constructor(arg.1, type_symbol);
        let type_args = self.all_type_args(arg.1);
        if type_args.is_empty() {
            return constructor;
        }

        let methods = constraints
            .into_iter()
            .flat_map(|trait_| self.resolve(trait_).as_trait().unwrap().methods.clone())
            .collect::<Vec<_>>();

        swc::Expr::Object(swc::ObjectLit {
            span: DUMMY_SP,
            props: methods
                .into_iter()
                .map(|method| self.trait_method_to_prop(constructor.clone(), arg.1, method))
                .collect(),
        })
    }

    fn trait_method_to_prop(
        &mut self,
        constructor: swc::Expr,
        constructor_type: TypeId,
        method: TraitMethod,
    ) -> swc::PropOrSpread {
        let key = swc::PropName::Ident(swc::IdentName::new(method.name.clone().into(), DUMMY_SP));
        let mut args = self
            .all_type_args(constructor_type)
            .into_iter()
            .map(|arg| self.handle_type_arg(arg).into())
            .collect::<Vec<_>>();
        args.insert(0, swc::Expr::from(swc::Null { span: DUMMY_SP }).into());
        let callee = swc::Callee::Expr(Box::new(
            member_chain(constructor, &[&method.name, "bind"]).into(),
        ));
        let value = Box::new(swc::Expr::Call(swc::CallExpr {
            callee,
            args,
            ..Default::default()
        }));

        swc::PropOrSpread::from(swc::Prop::KeyValue(swc::KeyValueProp { key, value }))
    }

    /// Resolve the original symbol behind a type.
    ///
    /// If the given type is a type ref with type arguments, the function
    /// returns the generic definition of the type (ir either a struct, enum or
    /// generic alias).
    pub fn resolve_type_symbol(&self, mut type_: TypeId) -> Option<TypeSymbolId> {
        while let Type::Ref(r) = self.resolve(type_) {
            type_ = r.target
        }
        self.symbols
            .find_id::<StructSymbolId, _>(|s| s.ty == type_)
            .map(Into::into)
            .or_else(|| {
                self.symbols
                    .find_id::<EnumSymbolId, _>(|s| s.ty == type_)
                    .map(Into::into)
            })
            .or_else(|| {
                self.symbols
                    .find_id::<TraitSymbolId, _>(|s| s.ty == type_)
                    .map(Into::into)
            })
            .or_else(|| {
                self.symbols
                    .find_id::<PrimitiveTypeSymbolId, _>(|s| s.ty == type_)
                    .map(Into::into)
            })
    }

    fn all_type_args(&self, type_: TypeId) -> Vec<(TypeParam, TypeId)> {
        let Type::Ref(r) = self.resolve(type_) else {
            return vec![];
        };
        let host_args = r
            .host_args
            .iter()
            .map(|(p, a)| (self.resolve(*p).as_param().cloned().unwrap(), *a))
            .collect::<Vec<_>>();

        let own_params = self.resolve(r.target).as_params().unwrap_or(&[]);
        let own_args = own_params
            .into_iter()
            .zip(&r.own_args)
            .map(|(param, arg)| (param.clone(), *arg))
            .collect::<Vec<_>>();

        host_args
            .into_iter()
            .chain(own_args)
            .filter(|(p, _)| p.constraints.as_ref().map_or(false, |c| !c.is_empty()))
            .collect()
    }
}

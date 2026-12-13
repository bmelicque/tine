mod binary;
mod block;
mod call;
mod dom;
mod ifs;
mod unary;
mod utils;

use super::{utils::ident_from_str, CodeGenerator};
use crate::{
    codegen::{
        statements::types::enums::TAG_SYMBOL,
        utils::{
            bin_expr, call, internal_construct, internal_method_call, member, number,
            safe_ident_from_str,
        },
    },
    ownership_analyser::OwnershipAction,
};
use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_checker::substitutions::Substitutions;
use tine_ir::{self as ir, Typed};
use tine_symbols::symbols::*;
use tine_types::types;

pub struct ExpressionResult {
    /// All the the statements needed to be ran before actually evaluating the expression
    pub prelim_stmts: Vec<swc::Stmt>,
    /// The actual expression
    pub expr: swc::Expr,
}
impl ExpressionResult {
    pub fn map<F>(mut self, f: F) -> Self
    where
        F: FnOnce(swc::Expr) -> swc::Expr,
    {
        self.expr = f(self.expr);
        self
    }
}
impl<T> From<T> for ExpressionResult
where
    T: Into<swc::Expr>,
{
    fn from(value: T) -> Self {
        Self {
            prelim_stmts: vec![],
            expr: value.into(),
        }
    }
}

impl CodeGenerator<'_, '_> {
    pub fn handle_expression(&mut self, node: ir::Expression) -> ExpressionResult {
        use ir::Expression::*;
        match node {
            Array(a) => self.handle_array(a.elements),
            Binary(b) => self.handle_binary_expression(b),
            BooleanLiteral(b) => ExpressionResult::from(self.handle_boolean_literal(b)),
            Block(b) => self.handle_block(b),
            Call(c) => self.handle_call(c),
            Element(e) => self.handle_element_expression(e),
            FloatLiteral(f) => ExpressionResult::from(self.handle_float_literal(f)),
            For(f) => self.handle_for_expression(f),
            ForIn(f) => self.handle_for_in_expression(f),
            Function(f) => self.handle_function_expression(f).into(),
            Identifier(i) => self.handle_identifier(i).into(),
            If(i) => self.handle_if_expression(i),
            Index(i) => self.handle_index_expression(i),
            IntLiteral(i) => ExpressionResult::from(self.handle_int_literal(i)),
            IntrinsicCall(i) => self.handle_intrinsic_call(i),
            IntrinsicConstruct(i) => self.handle_intrinsic_construct(i),
            Match(_) => panic!("match expressions should have been removed during lowering"),
            Member(m) => self.handle_member_expression(m),
            Method(m) => self.handle_method(m),
            StringLiteral(s) => self.handle_string_literal(s).into(),
            Struct(s) => self.handle_simple_struct(s),
            Unary(u) => self.handle_unary_expression(u),
            This(_) => swc::Expr::This(swc::ThisExpr { span: DUMMY_SP }).into(),
            Tuple(t) => self.handle_array(t.elements),
            TypeMatch(t) => self.handle_type_match(t),
        }
    }

    pub fn handle_array(&mut self, elements: Vec<ir::Expression>) -> ExpressionResult {
        let elements = elements
            .into_iter()
            .map(|e| self.handle_expression(e))
            .collect::<Vec<_>>();
        let (prelim_stmts, elems) = self.extract_necessary(elements);
        let expr = swc::Expr::Array(swc::ArrayLit {
            span: DUMMY_SP,
            elems: elems.into_iter().map(|e| Some(e.into())).collect(),
        });
        ExpressionResult { prelim_stmts, expr }
    }

    pub fn handle_boolean_literal(&mut self, b: ir::BooleanLiteral) -> swc::Expr {
        swc::Expr::from(swc::Bool {
            span: DUMMY_SP,
            value: b.value,
        })
    }

    pub fn handle_float_literal(&mut self, node: ir::FloatLiteral) -> swc::Expr {
        swc::Expr::from(swc::Number {
            span: DUMMY_SP,
            value: node.value,
            raw: None,
        })
    }

    fn handle_for_expression(&mut self, node: ir::ForExpression) -> ExpressionResult {
        let temp = self.get_temp_id();
        self.with_break_target(temp.clone(), node.ty, |self_| ExpressionResult {
            prelim_stmts: self_.for_to_swc_stmt(node),
            expr: temp.into(),
        })
    }

    fn handle_for_in_expression(&mut self, node: ir::ForInExpression) -> ExpressionResult {
        let temp = self.get_temp_id();
        self.with_break_target(temp.clone(), node.ty, |self_| ExpressionResult {
            prelim_stmts: self_.for_in_to_swc_stmt(node),
            expr: temp.into(),
        })
    }

    fn handle_function_expression(&mut self, node: ir::FunctionExpression) -> swc::ArrowExpr {
        let type_params = self.get_type_params(node.ty);
        let params = self.handle_function_params(type_params, node.params);
        let swc_body = self.handle_block_stmt(node.body).into();

        swc::ArrowExpr {
            params,
            body: Box::new(swc_body),
            ..Default::default()
        }
    }

    pub fn handle_identifier(&mut self, node: ir::Identifier) -> swc::Expr {
        if let Some(wk) = self.wellknown.identifiers.get(&node.symbol) {
            return wk(self, node);
        }
        if let SymbolId::Variant(v) = node.symbol {
            return self.handle_variant_construct(v);
        }
        let expr = self.symbol_to_expr(node.symbol);
        match self.identifier_ownership(&node) {
            OwnershipAction::Borrow | OwnershipAction::Copy | OwnershipAction::Move => expr,
            OwnershipAction::Clone => swc::Expr::Call(swc::CallExpr {
                callee: swc::Callee::Expr(Box::new(swc::Expr::Member(swc::MemberExpr {
                    span: DUMMY_SP,
                    obj: Box::new(expr),
                    prop: swc::MemberProp::Ident(ident_from_str("$clone").into()),
                }))),
                ..Default::default()
            }),
        }
    }

    pub fn symbol_to_expr(&mut self, symbol: SymbolId) -> swc::Expr {
        let name = self.symbols.get_symbol(symbol).name();
        match self.is_from_std(symbol) {
            true => member(ident_from_str("$"), name).into(),
            false => swc::Expr::Ident(safe_ident_from_str(name)),
        }
    }

    pub fn handle_int_literal(&mut self, node: ir::IntLiteral) -> swc::Expr {
        swc::Expr::from(swc::Number {
            span: DUMMY_SP,
            value: node.value as f64,
            raw: None,
        })
    }

    /// ```js
    /// Enum.Variant()
    /// ```
    fn handle_variant_construct(&mut self, v: VariantSymbolId) -> swc::Expr {
        let variant = self.symbols.get(v);
        let enum_ = variant.owner;
        let enum_name = self.symbol_name(enum_);
        let variant_name = &variant.name;
        let callee = swc::Callee::Expr(Box::new(swc::Expr::Member(swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(safe_ident_from_str(enum_name).into()),
            prop: swc::MemberProp::Ident(ident_from_str(variant_name).into()),
        })));

        swc::Expr::Call(swc::CallExpr {
            callee,
            ..Default::default()
        })
    }

    fn handle_index_expression(&mut self, node: ir::IndexExpression) -> ExpressionResult {
        let obj_result = self.handle_host(node.object, false);

        let prop = swc::MemberProp::Computed(swc::ComputedPropName {
            span: DUMMY_SP,
            expr: Box::new(swc::Expr::Lit(swc::Lit::Num(swc::Number {
                span: DUMMY_SP,
                value: node.index.1 as f64,
                raw: None,
            }))),
        });

        let expr = swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(obj_result.expr),
            prop,
        };

        ExpressionResult {
            prelim_stmts: obj_result.prelim_stmts,
            expr: expr.into(),
        }
    }

    fn handle_intrinsic_call(&mut self, node: ir::IntrinsicCall) -> ExpressionResult {
        let (prelim, args): (Vec<Vec<swc::Stmt>>, _) = node
            .args
            .into_iter()
            .map(|a| self.handle_expression(a))
            .map(|r| (r.prelim_stmts, r.expr.into()))
            .unzip();
        let name = self.symbol_name(node.callee);
        let prelim = prelim.into_iter().flatten().collect();
        let call = internal_method_call(name, args);
        ExpressionResult {
            prelim_stmts: prelim,
            expr: call.into(),
        }
    }

    fn handle_intrinsic_construct(&mut self, node: ir::IntrinsicConstruct) -> ExpressionResult {
        // FIXME: handle arguments
        let name = self.symbol_name(node.constructor);
        let call = internal_construct(name);
        ExpressionResult {
            prelim_stmts: vec![],
            expr: call.into(),
        }
    }

    pub fn handle_member_expression(&mut self, node: ir::MemberExpression) -> ExpressionResult {
        if let Some(transform) = self.wellknown.members.get(&node.member.1) {
            return transform(self, node.object);
        }
        let obj_result = self.handle_host(node.object, false);

        let prop_name = &self.symbols.get(node.member.1).name;
        let prop = swc::MemberProp::Ident(ident_from_str(&prop_name).into());

        let expr = swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(obj_result.expr),
            prop,
        };

        ExpressionResult {
            prelim_stmts: obj_result.prelim_stmts,
            expr: expr.into(),
        }
    }

    pub fn handle_method(&mut self, node: ir::MethodExpression) -> ExpressionResult {
        if let Some(known) = self.wellknown.methods.get(&node.method.1) {
            return known(self, node);
        }

        let should_clone = self.method_ownership(&node) == OwnershipAction::Clone;

        let is_mutating = self.symbols.get(node.method.1).is_mutating();
        let obj_result = self.handle_host(node.host, is_mutating);
        let method_name = &self.symbols.get(node.method.1).name;
        let prop = swc::MemberProp::Ident(ident_from_str(&method_name).into());
        let callee = swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(obj_result.expr),
            prop,
        };

        if node.args.is_none() {
            return ExpressionResult {
                prelim_stmts: obj_result.prelim_stmts,
                expr: enclosed_method(callee),
            };
        }

        let args_results = node
            .args
            .unwrap()
            .into_iter()
            .map(|a| self.handle_expression(a))
            .collect::<Vec<_>>();
        let (prelim_stmts, args) = self.extract_necessary(args_results);

        let mut expr = swc::Expr::Call(swc::CallExpr {
            callee: swc::Callee::Expr(Box::new(callee.into())),
            args: args.into_iter().map(Into::into).collect(),
            ..Default::default()
        });
        if should_clone {
            expr = swc::Expr::Member(swc::MemberExpr {
                span: DUMMY_SP,
                obj: Box::new(expr),
                prop: swc::MemberProp::Ident(ident_from_str("$clone").into()),
            });
        }

        ExpressionResult { prelim_stmts, expr }
    }

    pub fn handle_host(
        &mut self,
        node: Option<Box<ir::Expression>>,
        mutate: bool,
    ) -> ExpressionResult {
        let Some(node) = node else {
            return ExpressionResult {
                prelim_stmts: vec![],
                expr: swc::Expr::This(swc::ThisExpr { span: DUMMY_SP }),
            };
        };
        let is_reactive = self.types.is_reactive(node.ty());
        let result = self.handle_expression(*node);
        let expr = match is_reactive {
            true => call(
                member(result.expr, if mutate { "$getMut" } else { "$get" }),
                vec![],
            )
            .into(),
            false => result.expr,
        };
        ExpressionResult {
            prelim_stmts: result.prelim_stmts,
            expr,
        }
    }

    pub fn handle_string_literal(&mut self, node: ir::StringLiteral) -> swc::Str {
        swc::Str {
            span: DUMMY_SP,
            value: node.value.into(),
            raw: None,
        }
    }

    fn handle_simple_struct(&mut self, node: ir::StructExpression) -> ExpressionResult {
        let constructor_name = self.make_constructor(node.ty, node.constructor.1.into());
        let expected_members = &self.symbols.get(node.constructor.1).members;
        let (prelim_stmts, args) = self.handle_struct_like_body(node, expected_members);
        let expr = swc::Expr::New(swc::NewExpr {
            callee: Box::new(constructor_name),
            args: Some(args.into_iter().map(Into::into).collect()),
            ..Default::default()
        });

        ExpressionResult { prelim_stmts, expr }
    }

    fn handle_struct_like_body(
        &mut self,
        node: ir::StructExpression,
        expected: &[MemberSymbolId],
    ) -> (Vec<swc::Stmt>, Vec<swc::Expr>) {
        let mut order = expected
            .into_iter()
            .map(|s| {
                let name = self.symbol_name(*s);
                node.fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| &self.symbols.get(f.name.1).name == name)
                    .unwrap()
                    .0
            })
            .collect::<Vec<_>>();

        let results = node
            .fields
            .into_iter()
            .map(|field| self.handle_expression(field.value))
            .collect::<Vec<_>>();
        let (prelim, mut args) = self.extract_all(results);

        for i in 0..args.len() {
            while order[i] != i {
                let next = order[i];
                args.swap(i, next);
                order.swap(i, next);
            }
        }
        (prelim, args)
    }

    fn make_constructor(&self, expr_ty: types::TypeId, constructor: TypeSymbolId) -> swc::Expr {
        let type_args = match self.types.get(expr_ty) {
            types::Type::Ref(r) => &r.own_args,
            _ => &vec![],
        };
        let constructor_type = self.symbol_type_id(constructor);
        let params = match self.types.get(constructor_type).as_params() {
            Some(p) => p.to_vec(),
            None => vec![],
        };
        let ty_args = Substitutions::with_initial(&params, type_args).into();

        let methods = match constructor {
            TypeSymbolId::Enum(s) => &self.symbols.get(s).methods,
            TypeSymbolId::Struct(s) => &self.symbols.get(s).methods,
            _ => panic!(),
        };

        let concrete_exists = methods
            .into_iter()
            .any(|m| self.symbols.get(*m).owner_args == ty_args);

        if concrete_exists {
            self.generate_constructor_name(constructor.into(), &ty_args)
        } else {
            let name = self.symbol_name(constructor);
            swc::Expr::Ident(safe_ident_from_str(name))
        }
    }

    fn handle_type_match(&mut self, expr: ir::TypeMatch) -> ExpressionResult {
        if let Some(matcher) = self.wellknown.type_matches.get(&expr.variant) {
            return matcher(self, *expr.expr).into();
        }
        let result = self.handle_expression(*expr.expr);
        let variant_index = self.find_variant_index(expr.variant);
        result.map(|e| bin_expr(tag(e), swc::BinaryOp::EqEqEq, number(variant_index as f64)).into())
    }
    fn find_variant_index(&self, variant: VariantSymbolId) -> usize {
        let enum_id = self.symbols.get(variant).owner;
        let all_variants = &self.symbols.get(enum_id).variants;
        all_variants
            .into_iter()
            .position(|&v| v == variant)
            .unwrap()
    }
}

fn tag(o: swc::Expr) -> swc::Expr {
    member(o, TAG_SYMBOL).into()
}

fn enclosed_method(expr: swc::MemberExpr) -> swc::Expr {
    let arguments = swc::ExprOrSpread {
        spread: Some(DUMMY_SP),
        expr: Box::new(ident_from_str("arguments").into()),
    };
    let stmt = swc::Stmt::Expr(swc::ExprStmt {
        span: DUMMY_SP,
        expr: Box::new(swc::Expr::Call(swc::CallExpr {
            callee: swc::Callee::Expr(Box::new(expr.into())),
            args: vec![arguments],
            ..Default::default()
        })),
    });
    swc::Expr::Fn(swc::FnExpr {
        ident: None,
        function: Box::new(swc::Function {
            body: Some(swc::BlockStmt {
                stmts: vec![stmt],
                ..Default::default()
            }),
            ..Default::default()
        }),
    })
}

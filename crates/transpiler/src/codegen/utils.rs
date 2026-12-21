use std::collections::{HashMap, HashSet};
use swc_common::{SyntaxContext, DUMMY_SP};
use swc_ecma_ast as swc;

use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

use super::CodeGenerator;

fn js_reserved_words() -> HashSet<&'static str> {
    [
        // ECMAScript Keywords
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "new",
        "null",
        "return",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
        // Strict Mode Future Reserved Words
        "let",
        "static",
        "implements",
        "interface",
        "package",
        "private",
        "protected",
        "public",
        // Literals
        "arguments",
        "eval",
    ]
    .iter()
    .copied()
    .collect()
}

/// Takes an identifier name and returns a safe version if it's reserved.
/// If not reserved, returns the name unchanged.
fn safe_identifier(name: &str) -> String {
    let reserved = js_reserved_words();
    if reserved.contains(name) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

pub fn safe_ident_from_str(name: &str) -> swc::Ident {
    swc::Ident {
        sym: safe_identifier(name).into(),
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        optional: false,
    }
}
pub fn ident_from_str(name: &str) -> swc::Ident {
    swc::Ident {
        sym: name.into(),
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        optional: false,
    }
}
pub fn unsafe_ident_from_str(name: &str) -> swc::Ident {
    swc::Ident {
        sym: name.into(),
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        optional: false,
    }
}

pub fn number(value: f64) -> swc::Number {
    swc::Number {
        span: DUMMY_SP,
        value,
        raw: None,
    }
}

pub fn create_str(text: &str) -> swc::Expr {
    swc::Expr::Lit(swc::Lit::Str(swc::Str {
        span: DUMMY_SP,
        value: text.into(),
        raw: None,
    }))
}

pub fn create_bool(value: bool) -> swc::Expr {
    swc::Expr::Lit(swc::Lit::Bool(swc::Bool {
        span: DUMMY_SP,
        value,
    }))
}

pub fn can_be_inlined(node: &ir::Statement) -> bool {
    match node {
        ir::Statement::Assignment(a) => can_expression_be_inlined(&a.value),
        ir::Statement::Expression(e) => can_expression_be_inlined(e),
        _ => false,
    }
}

pub fn can_expression_be_inlined(node: &ir::Expression) -> bool {
    match node {
        ir::Expression::Block(b) => can_block_be_inlined(b),
        ir::Expression::If(i) => can_ifexpr_be_inlined(i),
        ir::Expression::For(_) => false,
        ir::Expression::ForIn(_) => false,
        _ => true,
    }
}

pub fn can_block_be_inlined(block: &ir::Block) -> bool {
    block
        .statements
        .iter()
        .find(|st| !can_be_inlined(st))
        .is_none()
}

pub fn can_ifexpr_be_inlined(expr: &ir::IfExpression) -> bool {
    if !can_block_be_inlined(&expr.consequent) {
        return false;
    }
    match &expr.alternate {
        Some(alt) => can_block_be_inlined(alt),
        None => true,
    }
}

pub fn undefined() -> swc::Expr {
    swc::Expr::Ident(swc::Ident {
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        sym: "undefined".into(),
        optional: false,
    })
}

pub fn internal_method_call(name: &str, args: Vec<swc::ExprOrSpread>) -> swc::CallExpr {
    swc::CallExpr {
        callee: swc::Callee::Expr(Box::new(swc::Expr::Member(swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(swc::Expr::Ident(ident_from_str("$"))),
            prop: swc::MemberProp::Ident(ident_from_str(name).into()),
        }))),
        args,
        ..Default::default()
    }
}
// TODO: fields
pub fn internal_construct(name: &str) -> swc::Expr {
    swc::Expr::New(swc::NewExpr {
        callee: Box::new(swc::Expr::Member(swc::MemberExpr {
            span: DUMMY_SP,
            obj: Box::new(swc::Expr::Ident(ident_from_str("$"))),
            prop: swc::MemberProp::Ident(ident_from_str(name).into()),
        })),
        ..Default::default()
    })
}

impl CodeGenerator<'_, '_> {
    pub fn none(&mut self) -> swc::NewExpr {
        let args = vec![swc::ExprOrSpread {
            spread: None,
            expr: Box::new(create_str("None")),
        }];

        swc::NewExpr {
            span: DUMMY_SP,
            ctxt: SyntaxContext::empty(),
            callee: Box::new(swc::Expr::Member(swc::MemberExpr {
                span: DUMMY_SP,
                obj: Box::new(swc::Expr::Ident(ident_from_str("$"))),
                prop: swc::MemberProp::Ident(ident_from_str("Option").into()),
            })),
            args: Some(args),
            type_args: None,
        }
    }

    pub fn generate_constructor_name(
        &self,
        constructor_id: SymbolId,
        ty_args: &HashMap<types::TypeParam, types::TypeId>,
    ) -> swc::Expr {
        let name = self.symbols.get_symbol(constructor_id).name();
        let ty = safe_ident_from_str(name);

        let ty_args = ty_args
            .values()
            .filter(|&&type_| !self.types.get(type_).is_param_like())
            .copied()
            .collect::<Vec<_>>();

        match ty_args.len() {
            0 => ty.into(),
            _ => member(ty, &args_to_string(&ty_args)).into(),
        }
    }
}

/// Convert a `Vec<TypeId>` into a unique `String` that will not collide with
/// user-defined names
pub fn args_to_string(args: &[types::TypeId]) -> String {
    let str = args
        .into_iter()
        .map(|a| a.to_string())
        .collect::<Vec<_>>()
        .join("_");
    format!("${}", str)
}

pub fn member<E>(object: E, prop: &str) -> swc::MemberExpr
where
    E: Into<swc::Expr>,
{
    swc::MemberExpr {
        span: DUMMY_SP,
        obj: Box::new(object.into()),
        prop: swc::MemberProp::Ident(ident_from_str(prop).into()),
    }
}

pub fn member_chain<E>(object: E, props: &[&str]) -> swc::MemberExpr
where
    E: Into<swc::Expr>,
{
    let mut props = props.into_iter();
    let mut expr = member(object, props.next().unwrap());
    for prop in props {
        expr = member(expr, prop)
    }
    expr
}

pub fn bin_expr<L, R>(left: L, op: swc::BinaryOp, right: R) -> swc::BinExpr
where
    L: Into<swc::Expr>,
    R: Into<swc::Expr>,
{
    swc::BinExpr {
        span: DUMMY_SP,
        left: Box::new(left.into()),
        op,
        right: Box::new(right.into()),
    }
}

pub fn call<E>(callee: E, args: Vec<swc::Expr>) -> swc::CallExpr
where
    E: Into<swc::Expr>,
{
    swc::CallExpr {
        callee: swc::Callee::Expr(Box::new(callee.into())),
        args: args.into_iter().map(Into::into).collect(),
        ..Default::default()
    }
}
pub fn method_call<E>(object: E, method: &str, args: Vec<swc::Expr>) -> swc::CallExpr
where
    E: Into<swc::Expr>,
{
    let callee = member(object.into(), method);
    swc::CallExpr {
        callee: swc::Callee::Expr(Box::new(callee.into())),
        args: args.into_iter().map(Into::into).collect(),
        ..Default::default()
    }
}

pub fn method<E>(host: E, method: &str, args: Vec<swc::Expr>) -> swc::CallExpr
where
    E: Into<swc::Expr>,
{
    call(member(host, method), args)
}

pub fn rest(name: &str) -> swc::RestPat {
    let ident = ident_from_str(name);
    swc::RestPat {
        span: DUMMY_SP,
        dot3_token: DUMMY_SP,
        arg: Box::new(ident.into()),
        type_ann: None,
    }
}

pub fn assign(lhs: swc::Expr, op: swc::AssignOp, rhs: swc::Expr) -> swc::AssignExpr {
    let assign_target = match lhs {
        swc::Expr::Ident(i) => swc::SimpleAssignTarget::Ident(i.into()),
        swc::Expr::Member(m) => swc::SimpleAssignTarget::Member(m),
        _ => unreachable!(),
    };
    swc::AssignExpr {
        span: DUMMY_SP,
        op,
        left: assign_target.into(),
        right: Box::new(rhs),
    }
}

pub fn option(value: swc::Expr) -> swc::Expr {
    let callee = swc::Callee::Expr(Box::new(
        member(member(ident_from_str("$"), "Option"), "$from").into(),
    ));

    swc::Expr::Call(swc::CallExpr {
        callee,
        args: vec![value.into()],
        ..Default::default()
    })
}

pub fn ident_to_declaration(ident: swc::Ident) -> swc::Stmt {
    swc::Stmt::Decl(swc::Decl::Var(Box::new(swc::VarDecl {
        kind: swc::VarDeclKind::Let,
        decls: vec![swc::VarDeclarator {
            span: DUMMY_SP,
            name: swc::Pat::Ident(ident.into()),
            init: None,
            definite: false,
        }],
        ..Default::default()
    })))
}

#[cfg(test)]
pub fn mock_generator() -> CodeGenerator<'static, 'static> {
    use tine_checker::TypeChecker;
    use tine_common::module_path::ModulePath;

    let tc = TypeChecker::new();
    let (types, symbols) = tc.unbox();
    let types = Box::leak(Box::new(types));
    let symbols = Box::leak(Box::new(symbols));
    CodeGenerator::new(ModulePath::Virtual("".to_string()), types, symbols)
}

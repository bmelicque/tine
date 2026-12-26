use tine_ast::*;
use tine_common::locations::{Locatable, Location};

use crate::derives::common::{derive_implemented_type, derive_param_binders};

pub fn derive_struct(def: &StructDefinition, at: Location) -> Implementation {
    let loc = at.zeroed();

    let implemented_type = derive_implemented_type(&def.name, &def.params, loc);
    let param_binders = derive_param_binders(&def.params, "FromJson", loc);

    let fields = def
        .body
        .iter()
        .flatten()
        .filter_map(|item| item.as_field())
        .filter_map(|field| Some((field.name.as_ref()?.as_str(), field.definition.as_ref()?)))
        .collect::<Vec<_>>();

    let parsing = parse_raw(loc);
    let value = result_ok(build_struct(implemented_type.name.clone(), &fields, loc));
    let statements = vec![parsing.into(), value.into()];
    let method = MethodDefinition {
        loc,
        public: true,
        static_: true,
        name: Some(Identifier::new("fromJson", loc)),
        params: Some(FunctionParams {
            loc,
            params: vec![FunctionParam::full(
                Identifier::new("src", loc),
                Identifier::new("str", loc),
            )],
        }),
        return_type: Some(Type::Result(ResultType {
            loc,
            error: Some(Box::new(Identifier::new("str", loc).into())),
            ok: Some(Box::new(Identifier::new("Self", loc).into())),
        })),
        body: Some(Box::new(Expression::Block(BlockExpression {
            loc,
            statements,
        }))),
        ..Default::default()
    };

    Implementation {
        loc,
        implemented_type: Some(implemented_type),
        param_binders,
        body: Some(ImplementationBody {
            loc,
            items: vec![method],
        }),
    }
}

/// Parse raw JSON str into a `Json` object, returning an error if needed
fn parse_raw(loc: Location) -> VariableDeclaration {
    let parse_src = IntrinsicCall {
        loc,
        name: Identifier::new("parse", loc),
        args: vec![Identifier::new("src", loc).into()],
    };

    let ok_as_object = Expression::Path(PathExpression::from(vec![
        Identifier::new("ok", loc).into(),
        Identifier::new("asObject", loc).into(),
    ]));
    let ok_expr = Expression::Match(MatchExpression {
        loc,
        scrutinee: Some(Box::new(Expression::Call(CallExpression {
            loc,
            callee: Some(Box::new(ok_as_object)),
            type_args: None,
            args: vec![],
        }))),
        arms: Some(match_option(
            loc,
            Identifier::new("some", loc),
            return_result_error(StringLiteral::new("expected a JSON object", loc)),
        )),
    });
    let err_expr = return_result_error(Identifier::new("error", loc));

    VariableDeclaration {
        loc,
        public: true,
        pattern: Some(Identifier::new("json", loc).into()),
        value: Some(Expression::Match(MatchExpression {
            loc,
            scrutinee: Some(Box::new(Expression::Intrinsic(parse_src))),
            arms: Some(match_result(loc, ok_expr, err_expr)),
        })),
        ..Default::default()
    }
}

fn build_struct(constructor: Identifier, fields: &[(&str, &Type)], loc: Location) -> Expression {
    Expression::Struct(StructExpression {
        loc,
        constructor: constructor.into(),
        fields: fields
            .into_iter()
            .filter_map(|f| build_struct_field(f, loc))
            .collect(),
    })
}

fn build_struct_field(field: &(&str, &Type), loc: Location) -> Option<StructExprField> {
    // `json.get($key)`
    let json_get_key = CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            Identifier::new("json", loc).into(),
            Identifier::new("get", loc).into(),
        ])))),
        type_args: None,
        args: vec![StringLiteral::new(field.0, loc).into()],
    };

    // FIXME:
    let some_expr = MatchExpression {
        loc,
        scrutinee: Some(Box::new(type_from_json(field.1, loc)?)),
        arms: Some(match_result(
            loc,
            Identifier::new("ok", loc),
            return_result_error(Identifier::new("error", loc)),
        )),
    };
    let none_expr = return_result_error(StringLiteral::new(
        format!("missing field '{}'", field.0),
        loc,
    ));
    let value = MatchExpression {
        loc,
        scrutinee: Some(Box::new(Expression::Call(json_get_key))),
        arms: Some(match_option(loc, some_expr, none_expr)),
    };

    Some(StructExprField {
        loc,
        key: Some(StructExprFieldKey::Name(Identifier::new(field.0, loc))),
        value: Some(value.into()),
    })
}

// ----------------------------------
// -- Generating `T.fromJson(raw)` --
// ----------------------------------
fn type_from_json(type_: &Type, loc: Location) -> Option<Expression> {
    match type_ {
        // FIXME:
        Type::Array(_) => None,
        Type::Function(_) => None,
        Type::Map(_) => None,
        Type::Named(t) => Some(named_type_from_json(t, loc)),
        Type::Option(t) => Some(option_from_json(t, loc)),
        Type::Result(_) => None,
        // FIXME:
        Type::Tuple(_) => None,
    }
}
fn named_type_from_json(t: &NamedType, loc: Location) -> Expression {
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            t.name.clone().into(),
            Identifier::new("fromJson", loc).into(),
        ])))),
        type_args: None,
        args: vec![Identifier::new("some", loc).into()],
    })
}
fn option_from_json(t: &OptionType, loc: Location) -> Expression {
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            PathSegment {
                loc,
                ident: Identifier::new("Option", loc),
                generic_args: t.base.clone().map(|t| vec![*t]),
            },
            Identifier::new("fromjson", loc).into(),
        ])))),
        type_args: None,
        args: vec![Identifier::new("some", loc).into()],
    })
}

// ------------------------
// -- Match arms helpers --
// ------------------------

fn match_option<S, N>(loc: Location, some_expr: S, none_expr: N) -> Vec<MatchArm>
where
    S: Into<Expression>,
    N: Into<Expression>,
{
    vec![
        MatchArm {
            loc,
            pattern: Some(Box::new(Pattern::Call(CallPattern {
                loc,
                path: PathSegment::from(Identifier::new("Some", loc)).into(),
                args: vec![Identifier::new("some", loc).into()],
            }))),
            expression: Some(Box::new(some_expr.into())),
        },
        MatchArm {
            loc,
            pattern: Some(Box::new(Identifier::new("None", loc).into())),
            expression: Some(Box::new(none_expr.into())),
        },
    ]
}

fn match_result<Ok, Err>(loc: Location, ok_expr: Ok, err_expr: Err) -> Vec<MatchArm>
where
    Ok: Into<Expression>,
    Err: Into<Expression>,
{
    vec![
        MatchArm {
            loc,
            pattern: Some(Box::new(Pattern::Call(CallPattern {
                loc,
                path: PathSegment::from(Identifier::new("Ok", loc)).into(),
                args: vec![Identifier::new("ok", loc).into()],
            }))),
            expression: Some(Box::new(ok_expr.into())),
        },
        MatchArm {
            loc,
            pattern: Some(Box::new(Pattern::Call(CallPattern {
                loc,
                path: PathSegment::from(Identifier::new("Error", loc)).into(),
                args: vec![Identifier::new("error", loc).into()],
            }))),
            expression: Some(Box::new(err_expr.into())),
        },
    ]
}

// --------------------
// -- Result helpers --
// --------------------

fn return_result_error<E>(arg: E) -> BlockExpression
where
    E: Into<Expression>,
{
    let arg = arg.into();
    let loc = arg.loc();
    BlockExpression::from(Statement::Return(ReturnStatement::with_value(
        Expression::Intrinsic(IntrinsicCall {
            loc,
            name: Identifier::new("Error", loc),
            args: vec![arg],
        }),
        loc,
    )))
}

fn result_ok<E>(arg: E) -> Expression
where
    E: Into<Expression>,
{
    let arg = arg.into();
    let loc = arg.loc();
    Expression::Intrinsic(IntrinsicCall {
        loc,
        name: Identifier::new("Ok", loc),
        args: vec![arg],
    })
}

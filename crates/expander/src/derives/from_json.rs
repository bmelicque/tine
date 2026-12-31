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

    let from_json_value = from_json_value(implemented_type.name.clone(), &fields, loc);
    let from_json = from_json(implemented_type.name.clone(), loc);

    Implementation {
        loc,
        implemented_type: Some(implemented_type),
        param_binders,
        body: Some(ImplementationBody {
            loc,
            items: vec![from_json_value, from_json],
        }),
    }
}

fn from_json(constructor: Identifier, loc: Location) -> MethodDefinition {
    let parsing = VariableDeclaration {
        loc,
        public: true,
        pattern: Some(Identifier::new("json", loc).into()),
        value: Some(Expression::Match(MatchExpression {
            loc,
            scrutinee: Some(Box::new(Expression::Call(CallExpression {
                loc,
                callee: Some(Box::new(Expression::Path(PathExpression {
                    loc,
                    force_internal: true,
                    segments: vec![
                        Identifier::new("Json", loc).into(),
                        Identifier::new("parse", loc).into(),
                    ],
                }))),
                type_args: None,
                args: vec![Identifier::new("src", loc).into()],
            }))),
            arms: Some(match_result(
                loc,
                Identifier::new("ok", loc),
                return_result_error(Identifier::new("error", loc)),
            )),
        })),
        ..Default::default()
    };
    let from_json = Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            constructor.into(),
            Identifier::new("fromJsonValue", loc).into(),
        ])))),
        type_args: None,
        args: vec![Identifier::new("json", loc).into()],
    });
    let statements = vec![parsing.into(), from_json.into()];

    MethodDefinition {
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
    }
}

fn from_json_value(
    constructor: Identifier,
    fields: &[(&str, &Type)],
    loc: Location,
) -> MethodDefinition {
    let as_object = Expression::Match(MatchExpression {
        loc,
        scrutinee: Some(Box::new(Expression::Call(CallExpression {
            loc,
            callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
                Identifier::new("src", loc).into(),
                Identifier::new("asObject", loc).into(),
            ])))),
            type_args: None,
            args: vec![],
        }))),
        arms: Some(match_option(
            loc,
            Identifier::new("some", loc),
            return_result_error(StringLiteral::new("expected a JSON object", loc)),
        )),
    });
    let json = VariableDeclaration {
        loc,
        pattern: Some(Identifier::new("object", loc).into()),
        value: Some(as_object.into()),
        ..Default::default()
    };
    let value = result_ok(build_struct(constructor, fields, loc));
    let statements = vec![json.into(), value.into()];

    MethodDefinition {
        loc,
        public: true,
        static_: true,
        name: Some(Identifier::new("fromJsonValue", loc)),
        params: Some(FunctionParams {
            loc,
            params: vec![FunctionParam::full(
                Identifier::new("src", loc),
                Identifier::new("Json", loc),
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

/// Build a struct field like this:
///
/// ```tine
/// $field: match src.get($field) {
///     Some(some) => match $Type.fromJson(some) {
///         Ok(ok) => ok
///         Error(error) => { return Error(error) }
///     }
///     None => return Error("missing field '$field'")
/// }
/// ```
fn build_struct_field(field: &(&str, &Type), loc: Location) -> Option<StructExprField> {
    let json_get_field = CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            Identifier::new("object", loc).into(),
            Identifier::new("get", loc).into(),
        ])))),
        type_args: None,
        args: vec![StringLiteral::new(field.0, loc).into()],
    };

    let some_expr = field_value_from_json(field.1, loc)?;
    let none_expr = return_result_error(StringLiteral::new(
        format!("missing field '{}'", field.0),
        loc,
    ));
    let value = MatchExpression {
        loc,
        scrutinee: Some(Box::new(Expression::Call(json_get_field))),
        arms: Some(match_option(loc, some_expr, none_expr)),
    };

    Some(StructExprField {
        loc,
        key: Some(StructExprFieldKey::Name(Identifier::new(field.0, loc))),
        value: Some(value.into()),
    })
}

fn field_value_from_json(type_: &Type, loc: Location) -> Option<Expression> {
    if let Type::Tuple(type_) = type_ {
        return tuple_value_from_json(type_, loc);
    }

    Some(Expression::from(MatchExpression {
        loc,
        scrutinee: Some(Box::new(type_from_json(type_, loc)?)),
        arms: Some(match_result(
            loc,
            Identifier::new("ok", loc),
            return_result_error(Identifier::new("error", loc)),
        )),
    }))
}

fn tuple_value_from_json(type_: &TupleType, loc: Location) -> Option<Expression> {
    let elements = type_
        .elements
        .iter()
        .map(|type_| field_value_from_json(type_, loc))
        .collect::<Vec<_>>()
        .into_iter()
        .collect::<Option<Vec<_>>>()?;

    Some(Expression::Tuple(TupleExpression { loc, elements }))
}

// ---------------------------------------
// -- Generating `T.fromJsonValue(raw)` --
// ---------------------------------------

fn type_from_json(type_: &Type, loc: Location) -> Option<Expression> {
    match type_ {
        Type::Array(t) => array_type_from_json(t, loc),
        Type::Function(_) => None,
        Type::Map(_) => None,
        Type::Named(t) => Some(named_type_from_json(t, loc)),
        Type::Option(t) => Some(option_from_json(t, loc)),
        Type::Result(_) => None,
        Type::Tuple(_) => unreachable!("tuple type should be handled before this function"),
    }
}
fn array_type_from_json(t: &ArrayType, loc: Location) -> Option<Expression> {
    let method = PathExpression {
        loc,
        force_internal: true,
        segments: vec![
            PathSegment {
                loc,
                ident: Identifier::new("Array", loc),
                generic_args: Some(vec![t.element.as_deref()?.clone()]),
            },
            Identifier::new("fromJsonValue", loc).into(),
        ],
    };
    Some(Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(method.into())),
        type_args: None,
        args: vec![Identifier::new("some", loc).into()],
    }))
}
fn named_type_from_json(t: &NamedType, loc: Location) -> Expression {
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression::from(vec![
            t.name.clone().into(),
            Identifier::new("fromJsonValue", loc).into(),
        ])))),
        type_args: None,
        args: vec![Identifier::new("some", loc).into()],
    })
}
fn option_from_json(t: &OptionType, loc: Location) -> Expression {
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Path(PathExpression {
            loc,
            force_internal: true,
            segments: vec![
                PathSegment {
                    loc,
                    ident: Identifier::new("Option", loc),
                    generic_args: t.base.clone().map(|t| vec![*t]),
                },
                Identifier::new("fromJsonValue", loc).into(),
            ],
        }))),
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
        result_error(arg),
        loc,
    )))
}

fn result_error<E>(arg: E) -> Expression
where
    E: Into<Expression>,
{
    let arg = arg.into();
    let loc = arg.loc();
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Internal::ident("Error", loc).into())),
        type_args: None,
        args: vec![arg],
    })
}

fn result_ok<E>(arg: E) -> Expression
where
    E: Into<Expression>,
{
    let arg = arg.into();
    let loc = arg.loc();
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Internal::ident("Ok", loc).into())),
        type_args: None,
        args: vec![arg],
    })
}

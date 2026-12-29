use tine_ast::*;
use tine_common::locations::Location;

use crate::derives::common::{
    derive_implemented_type, derive_match_arm_pattern, derive_param_binders,
};

const HASH_INIT: i64 = 0x9747b28c;

pub fn derive_struct(def: &StructDefinition, at: Location) -> Implementation {
    let loc = at.zeroed();

    let implemented_type = derive_implemented_type(&def.name, &def.params, loc);
    let param_binders = derive_param_binders(&def.params, "Hash", loc);

    let stmts = match def.body.as_ref() {
        Some(s) => derive_struct_body(s, loc),
        None => vec![IntLiteral::new(HASH_INIT, loc).into()],
    };

    let method = method_definition(stmts, loc);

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

fn derive_struct_body(body: &Vec<StructItem>, at: Location) -> Vec<Statement> {
    let mut stmts = Vec::new();
    stmts.push(init_hash(at).into());
    body.into_iter()
        .filter_map(|f| f.as_field())
        .filter_map(|field| field.name.as_ref())
        .map(|id| hash_combine_assignment(field_hash(id.as_str().to_string(), at), at))
        .for_each(|stmt| stmts.push(stmt));
    stmts.push(Identifier::new("h".to_string(), at).into());
    stmts
}

pub fn derive_enum(def: &EnumDefinition, at: Location) -> Implementation {
    let loc = at.zeroed();

    let implemented_type = derive_implemented_type(&def.name, &def.params, loc);
    let param_binders = derive_param_binders(&def.params, "Hash", loc);

    let stmts = match def.items.as_ref() {
        Some(s) => derive_enum_body(s, loc),
        None => vec![IntLiteral::new(HASH_INIT, loc).into()],
    };

    let method = method_definition(stmts, loc);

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

fn derive_enum_body(body: &Vec<EnumItem>, loc: Location) -> Vec<Statement> {
    let mut stmts = Vec::new();
    stmts.push(init_hash(loc).into());

    let scrutinee = MemberExpression::this(loc);
    let arms = body
        .into_iter()
        .filter_map(|item| item.as_variant())
        .enumerate()
        .map(|(i, v)| derive_match_arm_from_variant(v, i, loc))
        .collect::<Vec<_>>();

    stmts.push(Statement::from(Expression::Match(MatchExpression {
        loc,
        scrutinee: Some(Box::new(scrutinee.into())),
        arms: Some(arms),
    })));

    stmts.push(Identifier::new("h".to_string(), loc).into());

    stmts
}

fn derive_match_arm_from_variant(v: &VariantDefinition, index: usize, loc: Location) -> MatchArm {
    let name = v.name.as_ref().map_or("", |n| n.as_str());
    let arg_count = v.body.as_ref().map_or(0, |b| b.elements.len());
    let pattern = derive_match_arm_pattern(name, "_", arg_count, loc);
    let expression = derive_arm_block_from_variant(v, index, loc);
    MatchArm {
        loc,
        pattern: Some(Box::new(pattern)),
        expression: Some(Box::new(expression.into())),
    }
}

fn derive_arm_block_from_variant(
    v: &VariantDefinition,
    index: usize,
    loc: Location,
) -> BlockExpression {
    let arg_count = v.body.as_ref().map_or(0, |b| b.elements.len());
    let mut statements = Vec::with_capacity(arg_count + 1);
    statements.push(hash_combine_assignment(hash_index(index, loc), loc));
    (0..arg_count)
        .map(|i| Expression::from(Identifier::new(format!("_{i}"), loc)))
        .for_each(|ident| statements.push(hash_combine_assignment(ident, loc)));

    BlockExpression { loc, statements }
}

/// `h = $hashCombine(h, field)`
fn hash_combine_assignment(combined: Expression, at: Location) -> Statement {
    let call = CallExpression {
        loc: at,
        callee: Some(Box::new(Internal::ident("hashCombine", at).into())),
        type_args: None,
        args: vec![Identifier::new("h", at).into(), combined],
    };
    Statement::Assignment(Assignment {
        loc: at,
        pattern: Some(Assignee::Path(Identifier::new("h".to_string(), at).into())),
        operator: AssignOperator::Assign,
        value: Some(call.into()),
    })
}

/// `$.hashInt(index)`
fn hash_index(index: usize, at: Location) -> Expression {
    Expression::Call(CallExpression {
        loc: at,
        callee: Some(Box::new(Internal::ident("hashInt", at).into())),
        type_args: None,
        args: vec![IntLiteral::new(index as i64, at).into()],
    })
}

fn init_hash(at: Location) -> VariableDeclaration {
    let pattern = Pattern::Identifier(IdentifierPattern {
        loc: at,
        mutable: true,
        identifier: Identifier::new("h".to_string(), at),
    });
    VariableDeclaration {
        loc: at,
        mutable: true,
        pattern: Some(pattern),
        value: Some(IntLiteral::new(HASH_INIT, at).into()),
        ..Default::default()
    }
}

/// Generate `.<name>.hash()`
fn field_hash(name: String, loc: Location) -> Expression {
    let field = MemberExpression::this_field(Identifier::new(name.clone(), loc), loc);
    Expression::Call(CallExpression {
        loc,
        callee: Some(Box::new(Expression::Member(MemberExpression::valid(
            field,
            Identifier::new("hash".to_string(), loc),
            loc,
        )))),
        args: vec![],
        type_args: None,
    })
}

fn method_definition(stmts: Vec<Statement>, at: Location) -> MethodDefinition {
    MethodDefinition {
        loc: at,
        docs: None,
        public: true,
        static_: false,
        mut_: false,
        name: Some(Identifier::new("hash".to_string(), at)),
        type_params: None,
        params: Some(FunctionParams {
            loc: at,
            params: vec![],
        }),
        return_type: Some(Type::Named(Identifier::new("int".to_string(), at).into())),
        body: Some(Box::new(Expression::Block(BlockExpression {
            loc: at,
            statements: stmts,
        }))),
    }
}

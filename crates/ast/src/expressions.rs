use std::fmt;

use ordered_float::OrderedFloat;
use tine_common::locations::{vec_loc, Locatable, Location};
use tine_macros::tree_struct;

use crate::{
    nodes::{ast_enum, operator_enum},
    walk::PushNodes,
    ElementExpression, ParamBinder,
};

use super::{types::Type, Loop, Pattern, Statement};

ast_enum!(Expression {
    Array(ArrayExpression),
    Binary(BinaryExpression),
    BooleanLiteral(BooleanLiteral),
    Block(BlockExpression),
    Call(CallExpression),
    Element(ElementExpression),
    Function(FunctionExpression),
    Identifier(Identifier),
    If(IfExpression),
    IntLiteral(IntLiteral),
    Internal(Internal),
    IfDecl(IfPatExpression),
    Invalid(InvalidExpression),
    Loop(Loop),
    Match(MatchExpression),
    Member(MemberExpression),
    Path(PathExpression),
    FloatLiteral(FloatLiteral),
    StringLiteral(StringLiteral),
    Struct(StructExpression),
    Tuple(TupleExpression),
    Unary(UnaryExpression),
});
impl From<Expression> for Option<Box<Expression>> {
    fn from(value: Expression) -> Self {
        Some(Box::new(value.into()))
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ArrayExpression {
    pub elements: Vec<Expression>,
}

impl ArrayExpression {
    pub fn new(elements: Vec<Expression>, loc: Location) -> Self {
        Self { loc, elements }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct Identifier {
    pub text: String,
}
impl Identifier {
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }

    pub fn new<S>(text: S, loc: Location) -> Self
    where
        S: Into<String>,
    {
        Self {
            loc,
            text: text.into(),
        }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IfPatExpression {
    pub pattern: Option<Pattern>,
    #[child]
    pub scrutinee: Option<Box<Expression>>,
    #[child]
    pub consequent: Option<BlockExpression>,
    #[child]
    pub alternate: Option<Box<Alternate>>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IfExpression {
    #[child]
    pub condition: Option<Box<Expression>>,
    #[child]
    pub consequent: Option<BlockExpression>,
    #[child]
    pub alternate: Option<Box<Alternate>>,
}

ast_enum!(
    Alternate {
        Block(BlockExpression),
        If(IfExpression),
        IfDecl(IfPatExpression),
    }
);
impl Into<Expression> for Alternate {
    fn into(self) -> Expression {
        match self {
            Alternate::Block(b) => Expression::Block(b),
            Alternate::If(i) => Expression::If(i),
            Alternate::IfDecl(i) => Expression::IfDecl(i),
        }
    }
}
impl<'a> PushNodes<'a> for Alternate {
    fn push_nodes(&'a self, stack: &mut Vec<crate::Node<'a>>) {
        match self {
            Alternate::Block(b) => b.push_children(stack),
            Alternate::If(i) => i.push_children(stack),
            Alternate::IfDecl(i) => i.push_children(stack),
        };
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IntLiteral {
    pub value: i64,
}
impl IntLiteral {
    pub fn new(value: i64, loc: Location) -> Self {
        Self { loc, value }
    }
}

/// An expression that ignores all context elements and bindings, only the
/// built-in ones
#[tree_struct(untyped)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Internal {
    #[child]
    pub expression: Box<Expression>,
}
impl Internal {
    pub fn new<E>(expression: E) -> Self
    where
        E: Into<Expression>,
    {
        let expression = expression.into();
        Self {
            loc: expression.loc(),
            expression: Box::new(expression),
        }
    }

    pub fn ident(name: &str, loc: Location) -> Self {
        Self::new(PathExpression::from(Identifier::new(name, loc)))
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InvalidExpression {}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MatchExpression {
    #[child]
    pub scrutinee: Option<Box<Expression>>,
    #[child]
    pub arms: Option<Vec<MatchArm>>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub pattern: Option<Box<Pattern>>,
    pub expression: Option<Box<Expression>>,
}
impl MatchArm {
    pub fn valid(pattern: Pattern, expression: Expression) -> Self {
        let loc = Location::merge(pattern.loc(), expression.loc());
        let pattern = Some(Box::new(pattern));
        let expression = Some(Box::new(expression));
        Self {
            loc,
            pattern,
            expression,
        }
    }
}
impl<'a> PushNodes<'a> for MatchArm {
    fn push_nodes(&'a self, stack: &mut Vec<crate::Node<'a>>) {
        self.expression.push_nodes(stack);
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StringLiteral {
    pub text: String,
}
impl StringLiteral {
    pub fn new<S>(text: S, loc: Location) -> Self
    where
        S: Into<String>,
    {
        Self {
            loc,
            text: text.into(),
        }
    }

    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FloatLiteral {
    pub value: OrderedFloat<f64>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BooleanLiteral {
    pub value: bool,
}
impl BooleanLiteral {
    pub fn new(value: bool, loc: Location) -> Self {
        Self { value, loc }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BinaryExpression {
    #[child]
    pub left: Option<Box<Expression>>,
    pub operator: BinaryOperator,
    #[child]
    pub right: Option<Box<Expression>>,
}
impl BinaryExpression {
    pub fn and(left: Expression, right: Expression, loc: Location) -> Self {
        Self {
            left: left.into(),
            operator: BinaryOperator::LAnd,
            right: right.into(),
            loc,
        }
    }
}

operator_enum!(BinaryOperator {
    Add => "+",
    Sub => "-",
    Mul => "*",
    Div => "/",
    Mod => "%",
    Pow => "**",

    EqEq => "==",
    Neq => "!=",
    Less => "<",
    Leq => "<=",
    Grt => ">",
    Geq => ">=",

    LAnd => "&&",
    LOr => "||",
});

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BlockExpression {
    #[child]
    pub statements: Vec<Statement>,
}
impl From<Statement> for BlockExpression {
    fn from(value: Statement) -> Self {
        Self {
            loc: value.loc(),
            statements: vec![value],
        }
    }
}
impl From<Expression> for BlockExpression {
    fn from(value: Expression) -> Self {
        Self::from(Into::<Statement>::into(value))
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CallExpression {
    #[child]
    pub callee: Option<Box<Expression>>,
    pub type_args: Option<Vec<Type>>,
    #[child]
    pub args: Vec<Expression>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MemberExpression {
    #[child]
    pub object: Option<Box<Expression>>,
    pub prop: Option<MemberProp>,
}
impl MemberExpression {
    pub fn root_expression(&self) -> Option<Expression> {
        let Some(object) = self.object.as_ref() else {
            return None;
        };

        match object.as_ref() {
            Expression::Member(expr) => expr.root_expression(),
            expr => Some(expr.clone()),
        }
    }

    pub fn this(at: Location) -> Self {
        Self {
            loc: at,
            object: None,
            prop: None,
        }
    }

    pub fn this_field<M>(member: M, loc: Location) -> Self
    where
        M: Into<MemberProp>,
    {
        Self {
            object: None,
            prop: Some(member.into()),
            loc,
        }
    }

    pub fn valid<O, M>(object: O, member: M, loc: Location) -> Self
    where
        O: Into<Expression>,
        M: Into<MemberProp>,
    {
        Self {
            object: Some(Box::new(object.into())),
            prop: Some(member.into()),
            loc,
        }
    }
}

ast_enum!(MemberProp {
    FieldName(Identifier),
    Index(IntLiteral),
});

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TupleExpression {
    #[child]
    pub elements: Vec<Expression>,
}
impl From<Vec<Expression>> for TupleExpression {
    fn from(value: Vec<Expression>) -> Self {
        Self {
            loc: vec_loc(&value).unwrap(),
            elements: value,
        }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UnaryExpression {
    pub operator: UnaryOperator,
    #[child]
    pub operand: Option<Box<Expression>>,
}

operator_enum!(UnaryOperator {
    Star => "*",
    Minus => "-",
    Bang => "!",
    Mut => "mut",
});

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FunctionExpression {
    pub name: Option<Identifier>,
    pub type_params: Option<Vec<ParamBinder>>,
    pub params: Option<FunctionParams>,
    pub return_type: Option<Type>,
    #[child]
    pub body: Option<Box<Expression>>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FunctionParams {
    pub params: Vec<FunctionParam>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FunctionParam {
    pub name: Option<Identifier>,
    pub type_annotation: Option<Type>,
}

impl FunctionParam {
    pub fn full<T>(name: Identifier, type_annotation: T) -> Self
    where
        T: Into<Type>,
    {
        let type_annotation = type_annotation.into();
        let loc = Location::merge(name.loc, type_annotation.loc());
        Self {
            loc,
            name: Some(name),
            type_annotation: Some(type_annotation),
        }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructExpression {
    pub constructor: PathExpression,
    pub fields: Vec<StructExprField>,
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PathExpression {
    /// Cannot be set by user, force internal-only
    pub force_internal: bool,
    pub segments: Vec<PathSegment>,
}
impl PathExpression {
    pub fn len(&self) -> usize {
        self.segments.len()
    }
}
impl From<Vec<PathSegment>> for PathExpression {
    fn from(segments: Vec<PathSegment>) -> Self {
        let first_loc = segments.first().unwrap().loc;
        let last_loc = segments.last().unwrap().loc;
        let loc = Location::merge(first_loc, last_loc);
        Self {
            loc,
            force_internal: false,
            segments,
        }
    }
}
impl<I: Into<PathSegment>> From<I> for PathExpression {
    fn from(value: I) -> Self {
        let segment = value.into();
        Self {
            loc: segment.loc,
            force_internal: false,
            segments: vec![segment],
        }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PathSegment {
    pub ident: Identifier,
    pub generic_args: Option<Vec<Type>>,
}
impl From<Identifier> for PathSegment {
    fn from(ident: Identifier) -> Self {
        Self {
            loc: ident.loc,
            ident,
            generic_args: None,
        }
    }
}

#[tree_struct(untyped)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StructExprField {
    pub key: Option<StructExprFieldKey>,
    pub value: Option<Expression>,
}

ast_enum!(StructExprFieldKey {
    Name(Identifier),
    MapKey(Expression),
});

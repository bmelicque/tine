use std::fmt::Display;

use crate::locations::Location;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub loc: Location,
    pub kind: DiagnosticKind,
}
impl Diagnostic {
    pub fn error(at: Location, kind: DiagnosticKind) -> Self {
        Self {
            level: DiagnosticLevel::Error,
            loc: at,
            kind,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    ArgumentCountMismatch {
        expected: usize,
        got: usize,
    },
    AssignmentToConstant {
        name: String,
    },
    CallbackParamCountMismatch {
        expected: usize,
        got: usize,
    },
    CannotFindModule {
        name: String,
    },
    CannotFindName {
        name: String,
    },
    CannotInferType,
    DuplicateAttribute {
        name: String,
    },
    DuplicateFieldName {
        name: String,
    },
    DuplicateIdentifier {
        name: String,
    },
    DuplicateMethodGeneric {
        name: String,
    },
    DuplicateMethodName {
        name: String,
    },
    ExpectedBlock,
    ExpectedBool {
        got: String,
    },
    ExpectedEnum,
    ExpectedFunctionGotType,
    ExpectedMapKey,
    ExpectedMember,
    ExpectedNumber {
        got: String,
    },
    ExpectedStruct,
    ExpectedStructGotEnum,
    ExpectedStructLikeBody,
    ExpectedToken {
        expected: Vec<String>,
    },
    ExpectedTrait,
    ExpectedTuple {
        got: String,
    },
    ExpectedTupleLikeBody,
    ExpectedType,
    ExpectedTypeAnnotation,
    ExpectedTypeGotValue,
    ExpectedValueGotType,
    ExpectedVariantUnit,
    FieldIsPrivate(String),
    FromJsonInvalidField {
        type_desc: String,
    },
    HostMutation,
    ItemDoesNotExist(String),
    ItemIsPrivate(String),
    InvalidAssignTarget,
    InvalidCondition {
        type_name: String,
    },
    InvalidIdentifierDollar,
    InvalidMember,
    InvalidPattern,
    InvalidTypeForOperator {
        operator: String,
        type_name: String,
    },
    InvalidTypeConstructor,
    IrrefutablePatternExpected,
    MethodIsPrivate(String),
    MethodExistsButWrongConstraints {
        host: String,
        name: String,
    },
    MismatchedBranchTypes {
        expected: String,
        got: String,
    },
    MismatchedTags {
        open: String,
        close: String,
    },
    MismatchedTypes {
        left_name: String,
        right_name: String,
    },
    MissingArguments,
    MissingBody,
    MissingCloseTag,
    MissingConsequent,
    MissingExpression,
    MissingMembers(Vec<String>),
    MissingName,
    MissingParams,
    MissingPattern,
    MissingType,
    MixedConcreteAndGenericTypeArgs,
    MutatingMethodOnImmutable,
    NegativeTupleIndex,
    NonExhaustiveMatch {
        missing: Vec<String>,
    },
    NonReactiveExpression,
    NoSelf,
    NotCallable {
        type_name: String,
    },
    NotDereferenceable {
        type_name: String,
    },
    NotEquatable(String),
    NotImplemented,
    NotIterable {
        type_name: String,
    },
    NotObjectSafe {
        trait_name: String,
        method_name: String,
    },
    PubMut,
    RefutablePatternExpected,
    StaticMutMethod,
    TooManyParams {
        expected: usize,
        got: usize,
    },
    TraitNotAllowedInExpression,
    TypeDoesNotImplementTrait {
        type_name: String,
        trait_name: String,
    },
    TypeDoesNotMatchHint,
    TypeTakesNoArguments {
        type_name: String,
        got: usize,
    },
    UnexpectedCallback {
        expected: String,
    },
    UnexpectedExpression,
    UnexpectedModuleTree,
    UnexpectedToken {
        token: String,
    },
    UnexpectedType,
    UnexpectedTypeParams,
    UnknownDeriveArgument,
    UnknownMacro,
    UnknownMember {
        member: String,
    },
    UnknownVariant {
        variant: String,
        enum_name: String,
    },
    WrongType {
        expected: String,
        got: String,
    },
}

impl Display for DiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ArgumentCountMismatch { expected, got } => {
                write!(f, "expected {} argument(s) but got {}", expected, got)
            }
            Self::AssignmentToConstant { name } => {
                write!(f, "assignment to constant `{}`", name)
            }
            Self::CallbackParamCountMismatch { expected, got } => {
                write!(f, "expected {} param(s) but got {}", expected, got)
            }
            Self::CannotFindModule { name } => {
                write!(f, "cannot find module `{}`", name)
            }
            Self::CannotFindName { name } => {
                write!(f, "cannot find name `{}` in scope", name)
            }
            Self::CannotInferType => write!(f, "cannot infer type"),
            Self::DuplicateAttribute { name } => {
                write!(f, "duplicate attribute: `{}`", name)
            }
            Self::DuplicateFieldName { name } => {
                write!(f, "duplicate field: `{}`", name)
            }
            Self::DuplicateIdentifier { name } => {
                write!(f, "duplicate identifier: `{}`", name)
            }
            Self::DuplicateMethodGeneric { name } => {
                write!(f, "a method with the name `{}` already exists on a generic implemetation of this type", name)
            }
            Self::DuplicateMethodName { name } => {
                write!(f, "duplicate method: `{}`", name)
            }
            Self::ExpectedBlock  => write!(f, "expected a block expression"),
            Self::ExpectedBool { got } => write!(f, "expected bool but got `{}`", got),
            Self::ExpectedEnum => write!(f, "expected an enum"),
            Self::ExpectedFunctionGotType => write!(f, "expected a function but got a type"),
            Self::ExpectedMapKey => write!(f, "expected map key but got an identifier"),
            Self::ExpectedMember => write!(f, "expected a member"),
            Self::ExpectedNumber { got } => write!(f, "expected number but got `{}`", got),
            Self::ExpectedStruct => write!(f, "expected a struct"),
            Self::ExpectedStructGotEnum => write!(f, "expected a struct but found an enum"),
            Self::ExpectedStructLikeBody => {
                write!(f, "expected struct-like body, got tuple-like body")
            }
            Self::ExpectedToken { expected } => write!(
                f,
                "expected one of the following tokens: `{}`",
                expected.join(", ")
            ),
            Self::ExpectedTrait  => write!(f, "expected a trait"),
            Self::ExpectedTuple { got } => write!(f, "expected tuple but got type `{}`", got),
            Self::ExpectedTupleLikeBody => {
                write!(f, "expected tuple-like body but got a struct-like body")
            }
            Self::ExpectedType => write!(f, "expected a type"),
            Self::ExpectedTypeAnnotation => write!(f, "expected a type hint"),
            Self::ExpectedTypeGotValue => write!(f, "expected a type but got a value"),
            Self::ExpectedValueGotType => write!(f, "expected a value but got a type"),
            Self::ExpectedVariantUnit => write!(f, "expected unit variant"),
            Self::FieldIsPrivate(s) => write!(f, "field `{}` is private", s),
            Self::FromJsonInvalidField { type_desc } => {
                write!(f, "{type_desc} do not implement `FromJson`")
            }
            Self::HostMutation => write!(f, "cannot mutate method host in a non-mut method"),
            Self::ItemDoesNotExist(s) => write!(f, "item `{}` does not exist in this module", s),
            Self::ItemIsPrivate(s) => write!(f, "item `{}` is private", s),
            Self::InvalidAssignTarget => write!(f, "invalid assign target"),
            Self::InvalidCondition { type_name } => {
                write!(
                    f,
                    "condition should evaluate to a boolean, got type `{}`",
                    type_name
                )
            }
            Self::InvalidIdentifierDollar => {
                write!(f, "identifiers containing '$' are reserved for builtins")
            }
            Self::InvalidMember => write!(f, "invalid member, expected field name or integer"),
            Self::InvalidPattern => write!(f, "pattern does not match expected type"),
            Self::InvalidTypeForOperator {
                operator,
                type_name,
            } => {
                write!(
                    f,
                    "invalid type `{}` for operator `{}`",
                    type_name, operator
                )
            }
            Self::InvalidTypeConstructor => write!(
                f,
                "invalid type constructor, expected a name, a map or a variant"
            ),
            Self::IrrefutablePatternExpected => write!(f, "irrefutable pattern expected"),
            Self::MethodIsPrivate(s) => write!(f, "method `{}` is private", s),
            Self::MethodExistsButWrongConstraints { host, name } => write!(f,"method '{name}' does exist on type `{host}` but its constraints were not satisfied"),
            Self::MismatchedBranchTypes { expected, got } => {
                write!(
                    f,
                    "mismatched branch types: expected `{}`, got `{}`",
                    expected, got
                )
            }
            Self::MismatchedTags { open, close } => {
                write!(
                    f,
                    "mismatched tag: got opening `{}` and closing `{}`",
                    open, close
                )
            }
            Self::MismatchedTypes {
                left_name,
                right_name,
            } => {
                write!(
                    f,
                    "mismatched types: got left type `{}` and right type `{}`",
                    left_name, right_name
                )
            }
            Self::MissingArguments => write!(f, "expected call arguments"),
            Self::MissingBody => write!(f, "expected function body"),
            Self::MissingCloseTag => write!(f, "missing close tag"),
            Self::MissingConsequent => write!(f, "expected consequent"),
            Self::MissingExpression => write!(f, "expected expression"),
            Self::MissingMembers(m) => write!(f, "missing members {}", list(&m.into_iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>())),
            Self::MissingName => write!(f, "expected a name"),
            Self::MissingParams => write!(f, "expected function parameters"),
            Self::MissingPattern => write!(f, "expected pattern"),
            Self::MissingType => write!(f, "expected type"),
            Self::MixedConcreteAndGenericTypeArgs => write!(f ,"mixed concrete type args with non-concrete types"),
            Self::MutatingMethodOnImmutable => write!(f, "invalid method call: this method is mutating but the object it was called from is immutable"),
            Self::NegativeTupleIndex => write!(f, "tuple index cannot be negative"),
            Self::NonExhaustiveMatch { missing } => {
                write!(f, "missing match arms {}", list(missing))
            }
            Self::NonReactiveExpression => write!(f, "expected a reactive expression"),
            Self::NoSelf=>write!(f, "cannot use `Self` type outside of a struct definition, enum definition, trait or `impl` block"),
            Self::NotCallable { type_name } => {
                write!(f, "type `{}` cannot be called", type_name)
            }
            Self::NotDereferenceable { type_name } => {
                write!(f, "type `{}` cannot be dereferenced", type_name)
            }
            Self::NotEquatable(name) => write!(f, "type `{name}` cannot be comared with either `==` nor `!=`"),
            Self::NotImplemented => write!(f, "feature not implemented yet"),
            Self::NotIterable { type_name } => {
                write!(f, "type `{}` cannot be iterated over", type_name)
            }
            Self::RefutablePatternExpected => {
                write!(f, "expected refutable pattern")
            }
            Self::StaticMutMethod => {
                write!(f, "methods cannot be both static and mutating")
            }
            Self::NotObjectSafe { trait_name, method_name } => {
                write!(f, "trait `{trait_name}` cannot be used as a type because method `{method_name}` is static")
            }
            Self::PubMut => write!(f, "cannot declare variables that are both public and mutable"),
            Self::TooManyParams { expected, got } => {
                write!(f, "expected {} parameter(s) but got {}", expected, got)
            }
            Self::TraitNotAllowedInExpression => write!(f, "traits are not allowed in expressions"),
            Self::TypeDoesNotImplementTrait { type_name, trait_name} => {
                write!(f, "type `{}` is expected to implement trait `{}` but does not", type_name, trait_name)
            }
            Self::TypeDoesNotMatchHint => write!(f, "type does not match hint"),
            Self::TypeTakesNoArguments { type_name, got } => {
                write!(f, "type `{type_name}` takes no arguments, got {got}")
            }
            Self::UnexpectedCallback { expected } => {
                write!(f, "expected type `{}` but got a callback", expected)
            }
            Self::UnexpectedToken { token } => {
                write!(f, "unexpected token: {}", token)
            }
            Self::UnexpectedType => write!(f, "unexpected type"),
            Self::UnexpectedTypeParams => write!(f, "unexpected type parameters"),
            Self::UnknownMacro => write!(f, "unknown macro"),
            Self::UnknownDeriveArgument => write!(f, "unknown derive argument"),
            Self::UnknownMember { member } => {
                write!(f, "unknown member `{}`", member)
            }
            Self::UnexpectedExpression => write!(f, "unexpected expression"),
            Self::UnexpectedModuleTree => write!(f, "unexpected module tree"),
            Self::UnknownVariant { variant, enum_name } => {
                write!(f, "unknown variant `{}` for enum `{}`", variant, enum_name)
            }
            Self::WrongType { expected, got } => {
                write!(f, "wrong type: expected `{}`, got `{}`", expected, got)
            }
        }
    }
}

fn list(items: &[String]) -> String {
    if items.len() > 2 {
        format!(
            "{}, {}, and {} more...",
            items[0],
            items[1],
            items.len() - 2
        )
    } else if items.len() == 2 {
        format!("{} and {}", items[0], items[1])
    } else if items.len() == 1 {
        format!("{}", items[0])
    } else {
        unreachable!()
    }
}

use crate::tokens::Token;

#[derive(Debug, Clone, PartialEq)]
pub enum ParserError {
    Resolve(ResolveError),
    Syntax(SyntaxError),
}
impl ParserError {
    pub fn message(self) -> String {
        use ParserError::*;
        match self {
            Resolve(err) => err.message(),
            Syntax(err) => format!("syntax error: {}", err.message()),
        }
    }
}
impl From<SyntaxError> for ParserError {
    fn from(value: SyntaxError) -> Self {
        Self::Syntax(value)
    }
}
impl From<ResolveError> for ParserError {
    fn from(value: ResolveError) -> Self {
        Self::Resolve(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResolveError {
    CannotFindModule { module_name: String },
}
impl ResolveError {
    pub fn message(self) -> String {
        use ResolveError::*;
        match self {
            CannotFindModule { module_name } => format!("cannot resolve module '{module_name}'"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxError {
    ExpectedArgumentList,
    ExpectedBlock,
    ExpectedClosingTag,
    ExpectedExpression,
    ExpectedFieldNameOrNumber,
    ExpectedFunctionParams,
    ExpectedIdentifier,
    ExpectedPattern,
    ExpectedTagAttributeValue,
    ExpectedTagName,
    ExpectedToken { expected: Vec<Token> },
    ExpectedType,
    ExpectedTypeAnnotation,
    MismatchedTags { opening: String, closing: String },
    UnexpectedToken { found: Token },
    UnexpectedTypeParams,
}

impl SyntaxError {
    pub fn message(self) -> String {
        use SyntaxError::*;

        match self {
            ExpectedArgumentList => "expected argument list".to_string(),
            ExpectedBlock => "expected a block".to_string(),
            ExpectedClosingTag => "expected a closing tag".to_string(),
            ExpectedExpression => "expected expression".to_string(),
            ExpectedFieldNameOrNumber => "expected field name or number".to_string(),
            ExpectedFunctionParams => "expected function params".to_string(),
            ExpectedIdentifier => "expected identifier".to_string(),
            ExpectedPattern => "expected pattern".to_string(),
            ExpectedTagAttributeValue => {
                "expected a tag attribute value, either a string or an expression wrapped in braces"
                    .to_string()
            }
            ExpectedTagName => "expected a tag name".to_string(),
            ExpectedToken { expected } => match expected.len() {
                0 => panic!(),
                1 => format!("expected '{}'", expected[0].to_string()),
                2.. => {
                    let mut expected = expected
                        .into_iter()
                        .map(|t| t.to_string())
                        .collect::<Vec<_>>();
                    let last = expected.pop().unwrap();
                    format!("expected {} or {}", expected.join(", "), last)
                }
            },
            ExpectedType => "expected a type".to_string(),
            ExpectedTypeAnnotation => "expected a type annotation".to_string(),
            MismatchedTags { opening, closing } => format!(
                "mismatched tags: closing tag '{closing}' does not match opening tag '{opening}'"
            ),
            UnexpectedToken { found } => {
                format!("unexpected token '{}'", found.to_string())
            }
            UnexpectedTypeParams => "unexpected type params".to_string(),
        }
    }
}

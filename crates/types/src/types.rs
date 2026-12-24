use crate::store::TypeStore;

pub type TypeId = u32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Boolean,
    Enum(EnumType),
    Float,
    Function(FunctionType),
    Generic(GenericDef),
    Integer,
    Param(TypeParam), // Represents a generic type parameter
    Placeholder(Placeholder),
    Ref(TypeRef),
    SelfType, // Represents the current type in a method context
    String,
    Struct(StructType),
    Trait(TraitType),
    Tuple(TupleType),
    Unit,
    Unknown,
}

impl Type {
    pub fn as_struct(&self) -> Option<&StructType> {
        match self {
            Self::Struct(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_enum(&self) -> Option<&EnumType> {
        match self {
            Self::Enum(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_function(&self) -> Option<&FunctionType> {
        match self {
            Self::Function(f) => Some(f),
            _ => None,
        }
    }

    pub fn as_trait(&self) -> Option<&TraitType> {
        match self {
            Self::Trait(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_ref(&self) -> Option<&TypeRef> {
        match self {
            Self::Ref(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_tuple(&self) -> Option<&TupleType> {
        match self {
            Self::Tuple(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_param(&self) -> Option<&TypeParam> {
        match self {
            Self::Param(p) => Some(p),
            _ => None,
        }
    }

    pub fn as_placeholder(&self) -> Option<&Placeholder> {
        match self {
            Self::Placeholder(t) => Some(t),
            _ => None,
        }
    }

    pub fn is_unknown(&self) -> bool {
        *self == Type::Unknown
    }

    pub fn is_function(&self) -> bool {
        match self {
            Self::Function(_) => true,
            _ => false,
        }
    }

    pub fn is_generic(&self) -> bool {
        match self {
            Self::Enum(e) => e.params.len() > 0,
            Self::Function(f) => f.params.len() > 0,
            Self::Generic(_) => true,
            Self::Struct(s) => s.params.len() > 0,
            Self::Trait(t) => t.params.len() > 0,
            _ => false,
        }
    }

    pub fn is_param_like(&self) -> bool {
        matches!(self, Type::Param(_) | Type::Placeholder(_) | Type::Trait(_))
    }

    pub fn is_trait(&self) -> bool {
        matches!(self, Type::Trait(_))
    }

    pub fn as_params(&self) -> Option<&[TypeParam]> {
        match self {
            Self::Enum(e) => Some(&e.params),
            Self::Function(f) => Some(&f.type_params),
            Self::Generic(g) => Some(&g.params),
            Self::Struct(s) => Some(&s.params),
            Self::Trait(t) => Some(&t.params),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct EnumType {
    /// This `id` is used to differentiate between enums with identical definitions,
    /// like `A :: True|False` and `B :: True|False`.
    ///
    /// In case this is a canonicalized generic, this id refers to the generic definition.
    pub id: TypeId,
    pub params: Vec<TypeParam>,
    pub variants: Vec<Variant>,
}

impl Into<Type> for EnumType {
    fn into(self) -> Type {
        Type::Enum(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Variant {
    pub name: String,
    pub args: Vec<TypeId>,
}
impl Variant {
    pub fn new(name: String, args: Vec<TypeId>) -> Self {
        Self { name, args }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct FunctionType {
    pub type_params: Vec<TypeParam>,
    pub params: Vec<TypeId>,
    pub return_type: TypeId,
}

impl Into<Type> for FunctionType {
    fn into(self) -> Type {
        Type::Function(self)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct TypeParam {
    pub name: String,
    pub id: TypeId,
    pub constraints: Option<Vec<TypeId>>,
}
impl Into<Type> for TypeParam {
    fn into(self) -> Type {
        Type::Param(self)
    }
}
impl TypeParam {
    pub fn has_constraints(&self) -> bool {
        self.constraints.as_ref().map_or(false, |c| c.len() > 0)
    }
}

/// Placeholders for types that have yet to be inferred.
///
/// Example use-cases:
/// - `let mut list = []` -> The inner type of the array has to be inferred
/// from later uses
/// - `Box { ... }` -> The type argument of `Box<T>` has to be inferred from
/// its content
/// - `fn (x) { ... }` -> Parts of the closure have to be inferred from its
/// context
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placeholder {
    pub id: TypeId,
}
impl Into<Type> for Placeholder {
    fn into(self) -> Type {
        Type::Placeholder(self)
    }
}

/// Used for generic type aliases
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct GenericDef {
    pub def: TypeId,
    pub params: Vec<TypeParam>,
}
impl Into<Type> for GenericDef {
    fn into(self) -> Type {
        Type::Generic(self)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct TypeRef {
    pub target: TypeId,
    pub own_args: Vec<TypeId>,
    // (param, arg) pairs
    pub host_args: Vec<(TypeId, TypeId)>,
    pub self_type: Option<TypeId>,
}
impl TypeRef {
    pub fn new(target: TypeId, own_args: Vec<TypeId>) -> Self {
        Self {
            target,
            own_args,
            ..Default::default()
        }
    }
}
impl Into<Type> for TypeRef {
    fn into(self) -> Type {
        Type::Ref(self)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct StructType {
    /// This `id` is used to differentiate between identically structured types,
    /// like `A :: (value number)` and `B :: (value number)`.
    ///
    /// In case this is a canonicalized generic, this id refers to the generic definition.
    pub id: TypeId,
    pub params: Vec<TypeParam>,
    pub fields: Vec<StructField>,
}

impl Into<Type> for StructType {
    fn into(self) -> Type {
        Type::Struct(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructField {
    pub name: String,
    pub def: TypeId,
}
impl StructField {
    pub fn new(name: String, def: TypeId) -> Self {
        Self { name, def }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct TraitType {
    pub params: Vec<TypeParam>,
    pub methods: Vec<TraitMethod>,
}

impl Into<Type> for TraitType {
    fn into(self) -> Type {
        Type::Trait(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TraitMethod {
    pub name: String,
    pub def: TypeId,
}
impl TraitMethod {
    pub fn new(name: String, def: TypeId) -> Self {
        Self { name, def }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct TupleType {
    pub params: Vec<TypeParam>,
    pub elements: Vec<TypeId>,
}
impl TupleType {
    pub fn get(&self, index: usize) -> TypeId {
        self.elements
            .get(index)
            .copied()
            .unwrap_or(TypeStore::UNKNOWN)
    }
}
impl From<Vec<TypeId>> for TupleType {
    fn from(elements: Vec<TypeId>) -> Self {
        Self {
            params: vec![],
            elements,
        }
    }
}
impl Into<Type> for TupleType {
    fn into(self) -> Type {
        Type::Tuple(self)
    }
}

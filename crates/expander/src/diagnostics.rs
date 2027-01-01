pub enum ExpanderError {
    DeriveMacroDoesNotApply { macro_name: String, to: String },
    TypeNotFromJson { type_desc: String },
    UnknownAttribute { attribute_name: String },
    UnknownDeriveMacro { macro_name: String },
}

impl ExpanderError {
    pub fn message(self) -> String {
        use ExpanderError::*;
        match self {
            DeriveMacroDoesNotApply { macro_name, to } => {
                format!("derive macro '{macro_name}' does not apply to {to}")
            }
            TypeNotFromJson { type_desc } => {
                format!("type error: {type_desc} do not implement `FromJson`")
            }
            UnknownAttribute { attribute_name } => format!("unknown attribute '{attribute_name}'"),
            UnknownDeriveMacro { macro_name } => format!("unknown derive macro '{macro_name}'"),
        }
    }
}

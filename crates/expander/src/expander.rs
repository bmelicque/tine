use tine_common::{
    diagnostics::{Diagnostic, DiagnosticLevel},
    locations::Location,
};

use crate::diagnostics::ExpanderError;

#[derive(Default)]
pub(crate) struct Expander {
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl Expander {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn error(&mut self, at: Location, error: ExpanderError) {
        self.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            loc: at,
            message: error.message(),
        });
    }
}

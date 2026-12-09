mod back_inference;
mod binary;
mod blocks;
mod calls;
mod conditions;
mod constructor_literals;
mod dom;
pub mod expressions;
mod functions;
mod intrinsic_calls;
mod loops;
mod matches;
mod member;
mod path;
mod unary;
mod utils;

pub use super::TypeChecker;
pub use path::PathContext;

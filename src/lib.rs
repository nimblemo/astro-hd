pub mod astro_calc;
pub mod calc;
pub mod circuit_score;
pub mod cli;
pub mod config;
pub mod data;
pub mod library;
#[cfg(feature = "rag")]
pub mod llama;
#[cfg(feature = "rag")]
pub mod local;
pub mod models;
#[cfg(feature = "rag")]
pub mod ocr;
pub mod pager;
pub mod query;
#[cfg(feature = "rag")]
pub mod rag;
#[cfg(feature = "rag")]
pub mod runtime;
pub mod scenario;
pub mod venus;

rust_i18n::i18n!("locales");

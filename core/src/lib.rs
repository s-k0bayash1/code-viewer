pub mod highlight;
pub mod index;
pub mod lang;
pub mod markdown;
pub mod resolve;

pub use highlight::highlight_lines;
pub use index::{Def, Index};
pub use lang::{lang_by_name, lang_for_path, LangDef, LANGS};
pub use markdown::render_markdown;
pub use resolve::{lookup, DefLookup};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod playground_tests;

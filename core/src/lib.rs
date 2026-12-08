pub mod highlight;
pub mod index;
pub mod lang;
pub mod markdown;

pub use highlight::highlight_lines;
pub use index::{Def, Index};
pub use lang::{lang_by_name, lang_for_path, LangDef, LANGS};
pub use markdown::render_markdown;

#[cfg(test)]
mod tests;

mod lexer;
mod parser;
mod tree;
mod words;
mod work;
mod writer;

/// Converts the script of a Hancom equation to LaTeX without math delimiters, or returns
/// `None` when the script is empty after trimming.
pub(crate) fn equation_to_latex(script: &str) -> Option<String> {
    let script = script.trim();
    if script.is_empty() {
        return None;
    }
    let tokens = lexer::tokenize(script);
    let tree = parser::parse(&tokens);
    Some(writer::write(&tree))
}

#[cfg(test)]
#[path = "equation.test.rs"]
mod tests;

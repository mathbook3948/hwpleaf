# Equations

Decides how the script of a Hancom equation becomes LaTeX.

## Background

HWP stores an equation as a script in Hancom's own equation language, and HWPX stores the same script. The reader needs math that KaTeX and MathJax both accept, whatever the script holds.

## Decisions

- A script passes through a lexer, a parser that builds a tree, and a writer, so output syntax never depends on input syntax.
- The writer always emits balanced, fully braced LaTeX, so no script can produce math that KaTeX or MathJax rejects.
- Where the equation document is silent or unclear, the output follows what Hancom Office prints.
- An equation is inline math inside its paragraph, and display math when it is the paragraph's only visible content.
- Nesting past a fixed depth is written flat, so no recursion goes deeper.
- Output size and work grow linearly with the script, and tests count work with a counter instead of reading a clock.

## Open

- `lsub` and `lsup` are written as empty-base scripts before the base, and the equation document gives only one unclear example.
- `ladder` and `sladder` are written as plain arrays, without their division brackets or carry lines.
- Symbols named in the document without a known glyph, such as `att`, `hund`, `thou`, `well`, `base`, and `benzene`, stay variables.

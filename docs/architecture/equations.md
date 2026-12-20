# Equations

Decides how the script of a Hancom equation becomes LaTeX.

## Background

HWP stores an equation as a script in Hancom's own equation language, and HWPX stores the same script. The reader needs math that KaTeX and MathJax both accept, whatever the script holds.

## Decisions

- One crate-private function turns a script into LaTeX without math delimiters, and returns nothing only for a script that is empty after trimming.
- A script passes through a lexer, a parser that builds a tree, and a writer, so output syntax never depends on input syntax.
- Spaces, tabs, and line breaks only separate terms, as the equation document says.
- A term is a run of tokens with no space between them, and `over`, `atop`, and `choose` take the term before and the term after.
- A script operator takes the glued run after it, or one group, or one command with its operands.
- Brackets inside a term group with their partner, and a closing bracket without an opener ends the term.
- A script on a letter run attaches to its last letter, and a second script of the same kind groups the first.
- A superscript on an empty or spacing base directly before `sqrt` is the root index.
- Keywords ignore case, except `lim` and `Lim`, `exp` and `Exp`, and the arrow words, where all capitals mean the double arrow.
- Greek words take their capital form from the first letter, and capitals that look like Latin letters are written upright in Latin.
- Words that are not keywords are variables.
- A letter run that is not a keyword but starts with one is that keyword and the rest, longest keyword first, as Hancom prints `rmCH_3 COOH` as upright CH3COOH, `tantheta` as tan θ, and `X(its)` as X(s).
- A keyword at the start of a run counts only in lower case, upper case, or capitalized, as Hancom prints `triangleDAE` as ∆DAE and not as the keyword `triangled` before AE.
- A keyword is never searched for inside a run after its first letter, so `abc` and `xsin` stay variables.
- Functions are upright, and the ones that take limits above and below write them with `\limits`.
- `deg` is the function and `DEG` is the degree sign.
- `rm`, `it`, and `bold` last until the next font word or the end of the group.
- A group keeps the font around it, and a font word inside the group is written as a wrapper of its own, so `it` inside a roman group is `\mathit`.
- Quoted text becomes `\text`, characters that LaTeX text mode cannot hold are written in math mode beside it, and CJK letters outside quotes are wrapped in `\text`.
- `#` and `&` outside a matrix or pile become a line break and a space, so no alignment marker reaches a bare formula.
- A row break never lets a following `[` become its optional argument.
- Every argument is braced and an empty one is written as `{}`, so `\frac`, `\sqrt`, and scripts never have an empty argument or a missing base.
- A `\left` without its `\right` is closed with `\right.`, and a `\right` without its `\left` is written as the bare bracket.
- A brace right after `LEFT` is the bracket `\{` when it pairs with a brace right after `RIGHT` or has no partner, and likewise for `RIGHT }`, a rule taken from Hancom-saved files since the equation spec does not define it.
- Control characters, combining marks, and invisible format characters are dropped, and every other Unicode character passes through.
- The private-use character U+E04D that Hancom's equation editor stores for the vertical bar, as in a conditional probability, is read as `|`, since Hancom prints it as that bar.
- Nesting beyond 64 levels is written flat, in the lexer, the parser, and every composite the parser builds, so no recursion is deeper than the limit.
- Output size and work grow linearly with the script, and tests count work with a counter instead of reading a clock.

## Open

- `lsub` and `lsup` are written as empty-base scripts before the base, and the equation document gives only one unclear example.
- `ladder`, `sladder`, and `longdiv` are written as plain arrays, without their division brackets or carry lines.
- Symbols named in the document without a known glyph, such as `att`, `hund`, `thou`, `well`, `base`, and `benzene`, stay variables.

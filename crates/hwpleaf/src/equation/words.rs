#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Sub,
    Sup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnvKind {
    Matrix,
    PMatrix,
    BMatrix,
    VMatrix,
    Cases,
    Aligned,
    Array(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DecorKind {
    Acute,
    Grave,
    Dot,
    DoubleDot,
    Hat,
    Check,
    Breve,
    Bar,
    Vec,
    Dyad,
    Under,
    Arch,
    Tilde,
    Overline,
    Underline,
}

impl DecorKind {
    pub(super) fn commands(self) -> (&'static str, &'static str) {
        match self {
            Self::Acute => ("\\acute", "\\acute"),
            Self::Grave => ("\\grave", "\\grave"),
            Self::Dot => ("\\dot", "\\dot"),
            Self::DoubleDot => ("\\ddot", "\\ddot"),
            Self::Hat => ("\\hat", "\\widehat"),
            Self::Check => ("\\check", "\\widecheck"),
            Self::Breve => ("\\breve", "\\breve"),
            Self::Bar => ("\\bar", "\\overline"),
            Self::Vec => ("\\vec", "\\overrightarrow"),
            Self::Dyad => ("\\overleftrightarrow", "\\overleftrightarrow"),
            Self::Under => ("\\underline", "\\underline"),
            Self::Arch => ("\\overset{\\frown}", "\\overset{\\frown}"),
            Self::Tilde => ("\\tilde", "\\widetilde"),
            Self::Overline => ("\\overline", "\\overline"),
            Self::Underline => ("\\underline", "\\underline"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FontKind {
    #[default]
    Italic,
    Roman,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FracKind {
    Over,
    Atop,
    Choose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cmd {
    Frac(FracKind),
    Sqrt,
    Root,
    Of,
    Script(Slot, bool),
    Left,
    Right,
    Env(EnvKind),
    Decor(DecorKind),
    Font(FontKind),
    Not,
    Bigg,
    Color,
    Rel,
    BuildRel,
    Ladder,
    LongDiv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    Letters,
    Atom(&'static str),
    Op(&'static str, bool),
    Cmd(Cmd),
}

pub(super) const LONGEST_KEYWORD: usize = 16;

pub(super) fn lookup(word: &str) -> Word {
    if let Some(found) = exact(word) {
        return found;
    }
    if word.len() > LONGEST_KEYWORD || !word.is_ascii() {
        return Word::Letters;
    }
    let mut buffer = [0u8; LONGEST_KEYWORD];
    for (slot, byte) in buffer.iter_mut().zip(word.bytes()) {
        *slot = byte.to_ascii_lowercase();
    }
    let Ok(lower) = std::str::from_utf8(&buffer[..word.len()]) else {
        return Word::Letters;
    };
    if word.bytes().all(|byte| byte.is_ascii_uppercase())
        && let Some(tex) = capitalized(lower)
    {
        return Word::Atom(tex);
    }
    if let Some((small, capital)) = greek(lower) {
        let starts_upper = word.bytes().next().is_some_and(|b| b.is_ascii_uppercase());
        return Word::Atom(if starts_upper { capital } else { small });
    }
    keyword(lower)
}

/// The length of the longest keyword that starts `word`, which is not a keyword itself, as the
/// Hancom equation editor reads `rmCH`, `tantheta`, and `itaq` as `rm CH`, `tan theta`, and
/// `it aq`. A prefix counts in lower case, upper case, or capitalized, so `triangleDAE` reads as
/// `triangle DAE` and not as `triangled AE`.
pub(super) fn keyword_prefix(word: &str) -> Option<usize> {
    if !matches!(lookup(word), Word::Letters) {
        return None;
    }
    let longest = word.len().saturating_sub(1).min(LONGEST_KEYWORD);
    (2..=longest).rev().find(|&end| {
        crate::work::add(1);
        word.get(..end).is_some_and(|prefix| {
            prefix.is_ascii() && one_case(prefix) && !matches!(lookup(prefix), Word::Letters)
        })
    })
}

fn one_case(word: &str) -> bool {
    let rest = word.get(1..).unwrap_or_default();
    word.bytes().all(|byte| byte.is_ascii_uppercase())
        || rest.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn exact(word: &str) -> Option<Word> {
    match word {
        "Lim" => Some(Word::Op("\\operatorname*{Lim}", false)),
        "Exp" => Some(Word::Op("\\operatorname{Exp}", false)),
        _ => None,
    }
}

fn capitalized(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "larrow" => "\\Leftarrow",
        "rarrow" => "\\Rightarrow",
        "uparrow" => "\\Uparrow",
        "downarrow" => "\\Downarrow",
        "udarrow" => "\\Updownarrow",
        "lrarrow" => "\\Leftrightarrow",
        "vert" => "\\|",
        "deg" => "\\degree",
        _ => return None,
    })
}

fn greek(lower: &str) -> Option<(&'static str, &'static str)> {
    Some(match lower {
        "alpha" => ("\\alpha", "\\mathrm{A}"),
        "beta" => ("\\beta", "\\mathrm{B}"),
        "gamma" => ("\\gamma", "\\Gamma"),
        "delta" => ("\\delta", "\\Delta"),
        "epsilon" => ("\\epsilon", "\\mathrm{E}"),
        "zeta" => ("\\zeta", "\\mathrm{Z}"),
        "eta" => ("\\eta", "\\mathrm{H}"),
        "theta" => ("\\theta", "\\Theta"),
        "iota" => ("\\iota", "\\mathrm{I}"),
        "kappa" => ("\\kappa", "\\mathrm{K}"),
        "lambda" => ("\\lambda", "\\Lambda"),
        "mu" => ("\\mu", "\\mathrm{M}"),
        "nu" => ("\\nu", "\\mathrm{N}"),
        "xi" => ("\\xi", "\\Xi"),
        "omicron" => ("o", "\\mathrm{O}"),
        "pi" => ("\\pi", "\\Pi"),
        "rho" => ("\\rho", "\\mathrm{P}"),
        "sigma" => ("\\sigma", "\\Sigma"),
        "tau" => ("\\tau", "\\mathrm{T}"),
        "upsilon" => ("\\upsilon", "\\Upsilon"),
        "phi" => ("\\phi", "\\Phi"),
        "chi" => ("\\chi", "\\mathrm{X}"),
        "psi" => ("\\psi", "\\Psi"),
        "omega" => ("\\omega", "\\Omega"),
        "vartheta" => ("\\vartheta", "\\Theta"),
        "varpi" => ("\\varpi", "\\Pi"),
        "varsigma" => ("\\varsigma", "\\Sigma"),
        "varupsilon" => ("\\upsilon", "\\Upsilon"),
        "varphi" => ("\\varphi", "\\Phi"),
        "varepsilon" => ("\\varepsilon", "\\mathrm{E}"),
        "varrho" => ("\\varrho", "\\mathrm{P}"),
        _ => return None,
    })
}

fn keyword(lower: &str) -> Word {
    if let Some(cmd) = command(lower) {
        return Word::Cmd(cmd);
    }
    if let Some((tex, limits)) = operator(lower) {
        return Word::Op(tex, limits);
    }
    atom(lower).map_or(Word::Letters, Word::Atom)
}

fn command(lower: &str) -> Option<Cmd> {
    Some(match lower {
        "over" => Cmd::Frac(FracKind::Over),
        "atop" => Cmd::Frac(FracKind::Atop),
        "choose" | "binom" => Cmd::Frac(FracKind::Choose),
        "sqrt" => Cmd::Sqrt,
        "root" => Cmd::Root,
        "of" => Cmd::Of,
        "sub" | "from" => Cmd::Script(Slot::Sub, false),
        "sup" | "to" => Cmd::Script(Slot::Sup, false),
        "lsub" => Cmd::Script(Slot::Sub, true),
        "lsup" => Cmd::Script(Slot::Sup, true),
        "left" => Cmd::Left,
        "right" => Cmd::Right,
        "matrix" => Cmd::Env(EnvKind::Matrix),
        "pmatrix" => Cmd::Env(EnvKind::PMatrix),
        "bmatrix" => Cmd::Env(EnvKind::BMatrix),
        "dmatrix" => Cmd::Env(EnvKind::VMatrix),
        "cases" => Cmd::Env(EnvKind::Cases),
        "pile" => Cmd::Env(EnvKind::Array('c')),
        "lpile" => Cmd::Env(EnvKind::Array('l')),
        "rpile" => Cmd::Env(EnvKind::Array('r')),
        "eqalign" => Cmd::Env(EnvKind::Aligned),
        "acute" => Cmd::Decor(DecorKind::Acute),
        "grave" => Cmd::Decor(DecorKind::Grave),
        "dot" => Cmd::Decor(DecorKind::Dot),
        "ddot" => Cmd::Decor(DecorKind::DoubleDot),
        "hat" => Cmd::Decor(DecorKind::Hat),
        "check" => Cmd::Decor(DecorKind::Check),
        "breve" => Cmd::Decor(DecorKind::Breve),
        "bar" => Cmd::Decor(DecorKind::Bar),
        "vec" => Cmd::Decor(DecorKind::Vec),
        "dyad" => Cmd::Decor(DecorKind::Dyad),
        "under" => Cmd::Decor(DecorKind::Under),
        "arch" => Cmd::Decor(DecorKind::Arch),
        "tilde" => Cmd::Decor(DecorKind::Tilde),
        "overline" => Cmd::Decor(DecorKind::Overline),
        "underline" => Cmd::Decor(DecorKind::Underline),
        "rm" => Cmd::Font(FontKind::Roman),
        "it" => Cmd::Font(FontKind::Italic),
        "bold" | "bf" => Cmd::Font(FontKind::Bold),
        "not" => Cmd::Not,
        "bigg" => Cmd::Bigg,
        "color" => Cmd::Color,
        "rel" => Cmd::Rel,
        "buildrel" => Cmd::BuildRel,
        "ladder" | "sladder" => Cmd::Ladder,
        "longdiv" => Cmd::LongDiv,
        _ => return None,
    })
}

fn operator(lower: &str) -> Option<(&'static str, bool)> {
    Some(match lower {
        "sum" => ("\\sum", true),
        "prod" => ("\\prod", true),
        "coprod" => ("\\coprod", true),
        "union" | "bigcup" => ("\\bigcup", true),
        "inter" | "bigcap" => ("\\bigcap", true),
        "bigsqcup" => ("\\bigsqcup", true),
        "bigoplus" => ("\\bigoplus", true),
        "bigotimes" => ("\\bigotimes", true),
        "bigodot" => ("\\bigodot", true),
        "bigvee" => ("\\bigvee", true),
        "bigwedge" => ("\\bigwedge", true),
        "biguplus" => ("\\biguplus", true),
        "smallprod" => ("\\prod", false),
        "int" => ("\\int", false),
        "oint" => ("\\oint", false),
        "dint" => ("\\iint", false),
        "tint" => ("\\iiint", false),
        "odint" => ("\\oiint", false),
        "otint" => ("\\oiiint", false),
        "lim" => ("\\lim", true),
        "max" => ("\\max", true),
        "min" => ("\\min", true),
        "det" => ("\\det", true),
        "gcd" => ("\\gcd", true),
        "pr" => ("\\Pr", true),
        "sin" => ("\\sin", false),
        "cos" => ("\\cos", false),
        "tan" => ("\\tan", false),
        "cot" => ("\\cot", false),
        "sec" => ("\\sec", false),
        "csc" => ("\\csc", false),
        "cosec" => ("\\operatorname{cosec}", false),
        "sinh" => ("\\sinh", false),
        "cosh" => ("\\cosh", false),
        "tanh" => ("\\tanh", false),
        "coth" => ("\\coth", false),
        "log" => ("\\log", false),
        "ln" => ("\\ln", false),
        "lg" => ("\\lg", false),
        "exp" => ("\\exp", false),
        "arcsin" => ("\\arcsin", false),
        "arccos" => ("\\arccos", false),
        "arctan" => ("\\arctan", false),
        "arc" => ("\\operatorname{arc}", false),
        "asin" => ("\\operatorname{asin}", false),
        "acos" => ("\\operatorname{acos}", false),
        "atan" => ("\\operatorname{atan}", false),
        "mod" => ("\\operatorname{mod}", false),
        "lcm" => ("\\operatorname{lcm}", true),
        "hom" => ("\\hom", false),
        "ker" => ("\\ker", false),
        "deg" => ("\\deg", false),
        "arg" => ("\\arg", false),
        "dim" => ("\\dim", false),
        "if" => ("\\mathrm{if}", false),
        "for" => ("\\mathrm{for}", false),
        "and" => ("\\mathrm{and}", false),
        _ => return None,
    })
}

fn atom(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "times" => "\\times",
        "div" | "divide" => "\\div",
        "cdot" => "\\cdot",
        "circ" => "\\circ",
        "bullet" => "\\bullet",
        "ast" => "\\ast",
        "star" => "\\star",
        "bigcirc" => "\\bigcirc",
        "pm" | "plusminus" => "\\pm",
        "mp" | "minusplus" => "\\mp",
        "oplus" | "xor" => "\\oplus",
        "ominus" => "\\ominus",
        "otimes" => "\\otimes",
        "odot" => "\\odot",
        "oslash" => "\\oslash",
        "vee" | "lor" => "\\vee",
        "wedge" | "land" => "\\wedge",
        "sqcap" => "\\sqcap",
        "sqcup" => "\\sqcup",
        "uplus" => "\\uplus",
        "cup" | "smallunion" => "\\cup",
        "cap" | "smallinter" => "\\cap",
        "subset" => "\\subset",
        "supset" => "\\supset",
        "subseteq" => "\\subseteq",
        "supseteq" => "\\supseteq",
        "sqsubset" => "\\sqsubset",
        "sqsupset" => "\\sqsupset",
        "sqsubseteq" => "\\sqsubseteq",
        "sqsupseteq" => "\\sqsupseteq",
        "in" => "\\in",
        "owns" | "ni" => "\\ni",
        "notin" => "\\notin",
        "leq" | "le" => "\\leq",
        "geq" | "ge" => "\\geq",
        "neq" | "ne" => "\\neq",
        "equiv" | "identical" => "\\equiv",
        "approx" => "\\approx",
        "sim" => "\\sim",
        "simeq" => "\\simeq",
        "cong" => "\\cong",
        "asymp" => "\\asymp",
        "doteq" => "\\doteq",
        "image" => "\\fallingdotseq",
        "reimage" => "\\risingdotseq",
        "propto" => "\\propto",
        "prec" => "\\prec",
        "succ" => "\\succ",
        "ll" => "\\ll",
        "gg" => "\\gg",
        "dsum" => "\\dotplus",
        "inf" | "infinity" => "\\infty",
        "partial" => "\\partial",
        "nabla" => "\\nabla",
        "therefore" => "\\therefore",
        "because" => "\\because",
        "forall" => "\\forall",
        "exist" | "exists" => "\\exists",
        "lnot" | "neg" => "\\neg",
        "emptyset" => "\\emptyset",
        "prime" => "\\prime",
        "angle" => "\\angle",
        "msangle" => "\\measuredangle",
        "sangle" => "\\sphericalangle",
        "rtangle" => "\\llcorner",
        "triangle" => "\\triangle",
        "triangled" => "\\triangledown",
        "diamond" => "\\diamond",
        "dagger" => "\\dagger",
        "ddagger" => "\\ddagger",
        "hbar" => "\\hbar",
        "aleph" => "\\aleph",
        "imath" => "\\imath",
        "jmath" => "\\jmath",
        "ohm" => "\\Omega",
        "ell" | "liter" => "\\ell",
        "wp" => "\\wp",
        "imag" => "\\Im",
        "real" => "\\Re",
        "angstrom" => "\\mathring{A}",
        "cdots" => "\\cdots",
        "ldots" | "dots" => "\\ldots",
        "vdots" => "\\vdots",
        "ddots" => "\\ddots",
        "vdash" => "\\vdash",
        "bot" => "\\bot",
        "top" => "\\top",
        "models" => "\\models",
        "laplace" => "\\mathcal{L}",
        "centigrade" => "{}^{\\circ}\\mathrm{C}",
        "fahrenheit" => "{}^{\\circ}\\mathrm{F}",
        "lslant" => "/",
        "rslant" => "\\backslash",
        "vert" | "lline" | "rline" => "|",
        "dline" | "rdline" | "ldline" => "\\|",
        "backslash" => "\\backslash",
        "lbrace" => "\\{",
        "rbrace" => "\\}",
        "lfloor" => "\\lfloor",
        "rfloor" => "\\rfloor",
        "lceil" => "\\lceil",
        "rceil" => "\\rceil",
        "langle" => "\\langle",
        "rangle" => "\\rangle",
        "larrow" => "\\leftarrow",
        "rarrow" => "\\rightarrow",
        "uparrow" => "\\uparrow",
        "downarrow" => "\\downarrow",
        "udarrow" => "\\updownarrow",
        "lrarrow" => "\\leftrightarrow",
        "nwarrow" => "\\nwarrow",
        "nearrow" => "\\nearrow",
        "swarrow" => "\\swarrow",
        "searrow" => "\\searrow",
        "hookleft" => "\\hookleftarrow",
        "hookright" => "\\hookrightarrow",
        "mapsto" => "\\mapsto",
        _ => return None,
    })
}

pub(super) const DELIMITERS: [&str; 17] = [
    "\\{",
    "\\}",
    "\\langle",
    "\\rangle",
    "\\lfloor",
    "\\rfloor",
    "\\lceil",
    "\\rceil",
    "|",
    "\\|",
    "/",
    "\\backslash",
    "\\uparrow",
    "\\downarrow",
    "\\updownarrow",
    "\\Uparrow",
    "\\Downarrow",
];

#[cfg(test)]
#[path = "words.test.rs"]
mod tests;

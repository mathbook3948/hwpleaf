use super::*;

const CASES: &[(&str, &str)] = &[
    (
        "x = {-b +- sqrt {b^2 - 4ac}} over {2a}",
        "x=\\frac{-b\\pm\\sqrt{b^{2}-4ac}}{2a}",
    ),
    (
        "(a+b) ^{2} =a ^{2} +2ab+b ^{2}",
        "(a+b)^{2}=a^{2}+2ab+b^{2}",
    ),
    (
        "{\"123\"} over {123 sqrt {3466}} sum _{34} ^{12}",
        "\\frac{\\text{123}}{123\\sqrt{3466}}\\sum\\limits_{34}^{12}",
    ),
    (
        "10a^3 over b^2 times ~\u{25a1} ~\u{f7} b^3 over 2a =( 2a^2 over b )^3",
        "\\frac{10a^{3}}{b^{2}}\\times\\;\u{25a1}\\;\u{f7}\\frac{b^{3}}{2a}=(\\frac{2a^{2}}{b})^{3}",
    ),
    (
        "`(A UNION B)^C` =` A^C INTER B^C",
        "\\,(A\\bigcup B)^{C}\\,=\\,A^{C}\\bigcap B^{C}",
    ),
    (
        "int from 0 to 3 `^3sqrt{x^2 +1}dx",
        "\\int_{0}^{3}\\sqrt[3]{x^{2}+1}dx",
    ),
    (
        "X = bmatrix { 42 & 52 & 48 & 58 # 4 & 5 & 4 & 3 }",
        "X=\\begin{bmatrix}42 & 52 & 48 & 58 \\\\ 4 & 5 & 4 & 3\\end{bmatrix}",
    ),
    (
        "lim_N->inf 1 over N sum_n=1^N",
        "\\lim\\limits_{N\\rightarrow\\infty}\\frac{1}{N}\\sum\\limits_{n=1}^{N}",
    ),
    (
        "LEFT(SUM_k=1^n 1 over 2^k right)",
        "\\left(\\sum\\limits_{k=1}^{n}\\frac{1}{2^{k}}\\right)",
    ),
    (
        "cases {2x+y=4 # 3x-4y=-1}",
        "\\begin{cases}2x+y=4 \\\\ 3x-4y=-1\\end{cases}",
    ),
    (
        "{COLOR {255,0,255} {3}} over {4}",
        "\\frac{\\textcolor{#ff00ff}{3}}{4}",
    ),
    (
        "A REL <-> {+2} {-5} B",
        "A\\overset{+2}{\\underset{-5}{\\leftrightarrow}}B",
    ),
    (
        "A BUILDREL <-> {+2} B",
        "A\\overset{+2}{{\\leftrightarrow}}B",
    ),
    ("not = ", "{\\not=}"),
    (
        "alpha ALPHA Alpha beta GAMMA gamma",
        "\\alpha\\mathrm{A}\\mathrm{A}\\beta\\Gamma\\gamma",
    ),
    ("rm abc it def bold ghi", "\\mathrm{abc}def\\mathbf{ghi}"),
    ("a over b", "\\frac{a}{b}"),
    ("a atop b", "\\genfrac{}{}{0pt}{}{a}{b}"),
    ("1+x over 2", "\\frac{1+x}{2}"),
    ("sqrt x", "\\sqrt{x}"),
    ("sqrt {x+1}", "\\sqrt{x+1}"),
    ("root 3 of x", "\\sqrt[3]{x}"),
    ("root {n+1} of {x^2}", "\\sqrt[n+1]{x^{2}}"),
    ("x^2 y_1", "x^{2}y_{1}"),
    ("x sup 2 sub 1", "x_{1}^{2}"),
    ("x_1^2", "x_{1}^{2}"),
    ("x^a^b", "{x^{a}}^{b}"),
    ("x_a_b", "{x_{a}}_{b}"),
    ("a lsup 2 b", "{}^{2}ab"),
    ("a lsub 2 b", "{}_{2}ab"),
    ("sum from {i=1} to n a_i", "\\sum\\limits_{i=1}^{n}a_{i}"),
    ("sum_{i=1}^n a_i", "\\sum\\limits_{i=1}^{n}a_{i}"),
    ("prod_{k=1}^{n} k", "\\prod\\limits_{k=1}^{n}k"),
    ("coprod _{i} X_i", "\\coprod\\limits_{i}X_{i}"),
    ("int_0^1 f(x)dx", "\\int_{0}^{1}f(x)dx"),
    ("oint_C F", "\\oint_{C}F"),
    ("dint f", "\\iint f"),
    ("tint f", "\\iiint f"),
    ("odint f", "\\oiint f"),
    ("otint f", "\\oiiint f"),
    ("union _{i=1} ^n A_i", "\\bigcup\\limits_{i=1}^{n}A_{i}"),
    ("inter _{i} B_i", "\\bigcap\\limits_{i}B_{i}"),
    (
        "lim_{x->0} sin x over x",
        "\\lim\\limits_{x\\rightarrow0}\\sin\\frac{x}{x}",
    ),
    (
        "Lim_{n->inf} a_n",
        "\\operatorname*{Lim}_{n\\rightarrow\\infty}a_{n}",
    ),
    ("LEFT ( a over b RIGHT )", "\\left(\\frac{a}{b}\\right)"),
    ("LEFT [ a RIGHT ]", "\\left[a\\right]"),
    ("LEFT lbrace x RIGHT rbrace", "\\left\\{x\\right\\}"),
    ("LEFT { a _{n} RIGHT }", "\\left\\{a_{n}\\right\\}"),
    ("LEFT { x", "\\left\\{x\\right."),
    ("x RIGHT }", "x\\}"),
    ("sqrt { LEFT ( x RIGHT } y", "\\sqrt{\\left(x\\right.}y"),
    ("a ^{ LEFT ( b RIGHT } c", "a^{\\left(b\\right.}c"),
    ("{ x RIGHT } + y", "{x}+y"),
    ("LEFT {a over b} RIGHT )", "\\left.{\\frac{a}{b}}\\right)"),
    ("LEFT | x RIGHT |", "\\left|x\\right|"),
    ("LEFT || x RIGHT ||", "\\left\\|x\\right\\|"),
    ("LEFT < x RIGHT >", "\\left\\langle x\\right\\rangle"),
    (
        "LEFT lfloor x RIGHT rfloor",
        "\\left\\lfloor x\\right\\rfloor",
    ),
    ("LEFT lceil x RIGHT rceil", "\\left\\lceil x\\right\\rceil"),
    ("LEFT . x RIGHT )", "\\left.x\\right)"),
    ("LEFT ( x", "\\left(x\\right."),
    ("x RIGHT )", "x)"),
    ("LEFT ( LEFT [ x RIGHT ]", "\\left(\\left[x\\right]\\right."),
    (
        "matrix{a & b # c & d}",
        "\\begin{matrix}a & b \\\\ c & d\\end{matrix}",
    ),
    (
        "pmatrix{a & b # c & d}",
        "\\begin{pmatrix}a & b \\\\ c & d\\end{pmatrix}",
    ),
    (
        "bmatrix{a & b # c & d}",
        "\\begin{bmatrix}a & b \\\\ c & d\\end{bmatrix}",
    ),
    (
        "dmatrix{a & b # c & d}",
        "\\begin{vmatrix}a & b \\\\ c & d\\end{vmatrix}",
    ),
    (
        "cases{x & x>0 # -x & x<=0}",
        "\\begin{cases}x & x>0 \\\\ -x & x\\leq0\\end{cases}",
    ),
    (
        "pile{a # bb # ccc}",
        "\\begin{array}{c}a \\\\ bb \\\\ ccc\\end{array}",
    ),
    ("lpile{a # bb}", "\\begin{array}{l}a \\\\ bb\\end{array}"),
    ("rpile{a # bb}", "\\begin{array}{r}a \\\\ bb\\end{array}"),
    (
        "eqalign{a &= b+c # d &= e}",
        "\\begin{aligned}a & =b+c \\\\ d & =e\\end{aligned}",
    ),
    ("bar x", "\\bar{x}"),
    ("vec {AB}", "\\overrightarrow{AB}"),
    ("hat a", "\\hat{a}"),
    ("tilde {abc}", "\\widetilde{abc}"),
    ("dot x", "\\dot{x}"),
    ("ddot x", "\\ddot{x}"),
    ("acute a", "\\acute{a}"),
    ("grave a", "\\grave{a}"),
    ("check a", "\\check{a}"),
    ("breve a", "\\breve{a}"),
    ("under x", "\\underline{x}"),
    ("dyad AB", "\\overleftrightarrow{AB}"),
    ("arch AB", "\\overset{\\frown}{AB}"),
    ("overline xy", "\\overline{xy}"),
    ("underline xy", "\\underline{xy}"),
    ("not =", "{\\not=}"),
    ("not in", "{\\not\\in}"),
    ("rm abc it def", "\\mathrm{abc}def"),
    ("bold x+y", "\\mathbf{x+y}"),
    (
        "\"hello world\" + \"50% off & more_#\"",
        "\\text{hello world}+\\text{50\\% off \\& more\\_\\#}",
    ),
    ("sin x + cos y", "\\sin x+\\cos y"),
    ("sinx", "\\sin x"),
    (
        "alpha beta gamma delta epsilon",
        "\\alpha\\beta\\gamma\\delta\\epsilon",
    ),
    (
        "ALPHA Beta GAMMA OMEGA",
        "\\mathrm{A}\\mathrm{B}\\Gamma\\Omega",
    ),
    (
        "theta vartheta pi varpi sigma varsigma phi varphi",
        "\\theta\\vartheta\\pi\\varpi\\sigma\\varsigma\\phi\\varphi",
    ),
    ("A <= B >= C != D == E", "A\\leq B\\geq C\\neq D\\equiv E"),
    (
        "a -> b <- c <-> d => e <=> f",
        "a\\rightarrow b\\leftarrow c\\leftrightarrow d\\Rightarrow e\\Leftrightarrow f",
    ),
    (
        "a larrow b rarrow c LARROW d RARROW e",
        "a\\leftarrow b\\rightarrow c\\Leftarrow d\\Rightarrow e",
    ),
    ("x # y & z", "x\\\\y\\;z"),
    ("a ~ b ` c", "a\\;b\\,c"),
    ("a'", "a^{\\prime}"),
    ("a''", "a^{\\prime\\prime}"),
    ("f'(x)", "f^{\\prime}(x)"),
    ("x +- y -+ z", "x\\pm y\\mp z"),
    ("a times b div c cdot d", "a\\times b\\div c\\cdot d"),
    (
        "a cdots b ldots c vdots d ddots e",
        "a\\cdots b\\ldots c\\vdots d\\ddots e",
    ),
    (
        "inf partial nabla therefore because forall exist",
        "\\infty\\partial\\nabla\\therefore\\because\\forall\\exists",
    ),
    (
        "a in B notin C subset D supset E subseteq F supseteq G cap H cup I",
        "a\\in B\\notin C\\subset D\\supset E\\subseteq F\\supseteq G\\cap H\\cup I",
    ),
    (
        "emptyset angle triangle deg DEG hbar aleph",
        "\\emptyset\\angle\\triangle\\deg\\degree\\hbar\\aleph",
    ),
    ("x = y # z", "x=y\\\\z"),
    ("{a over b} over c", "\\frac{\\frac{a}{b}}{c}"),
    ("a over b over c", "\\frac{\\frac{a}{b}}{c}"),
    ("{ { { x } } }", "{{{x}}}"),
    ("}}} x {{{", "x{{{{}}}}"),
    ("x^", "x^{{}}"),
    ("_ ", "{{}}_{{}}"),
    ("^2", "{{}}^{2}"),
    ("{}^2", "{{}}^{2}"),
    ("over", "\\frac{{}}{{}}"),
    ("sqrt", "\\sqrt{{}}"),
    ("LEFT", "\\left.\\right."),
    ("left ( right", "\\left(\\right."),
    ("a b c", "abc"),
    ("#", "\\\\"),
    ("&", "\\;"),
    ("\"", "{}"),
    ("\"unterminated", "\\text{unterminated}"),
    ("\\ $ % @", "\\backslash\\$\\%@"),
    ("x#y", "x\\\\y"),
    ("bigg ( x bigg )", "\\bigg(x)"),
    ("a choose b", "\\binom{a}{b}"),
    ("n binom k", "\\binom{n}{k}"),
    ("x_{\\{a\\}}", "x_{\\backslash{a\\backslash}}"),
    ("LEFT lline x RIGHT rline", "\\left|x\\right|"),
    (
        "matrix{a_{1} &b_{1}&c_{1} # a_{2}&b_{2}&c_{2} # a_{3}&b_{3}&c_{3}}",
        "\\begin{matrix}a_{1} & b_{1} & c_{1} \\\\ a_{2} & b_{2} & c_{2} \\\\ a_{3} & b_{3} & c_{3}\\end{matrix}",
    ),
    ("bigg / {x+y} over {x-y}", "\\bigg/\\frac{x+y}{x-y}"),
    (
        "LADDER {2&12&28#2&6&14#3&7&}",
        "\\begin{array}{ccc}2 & 12 & 28 \\\\ 2 & 6 & 14 \\\\ 3 & 7 & \\end{array}",
    ),
    (
        "SLADDER {2&12&#2&6&0#2&3&0#1&1&}",
        "\\begin{array}{ccc}2 & 12 &  \\\\ 2 & 6 & 0 \\\\ 2 & 3 & 0 \\\\ 1 & 1 & \\end{array}",
    ),
    (
        "LONGDIV {6}{422}{2532#24#13#12#12#12#0}",
        "\\begin{array}{r}422 \\\\ 6\\overline{)\\,2532} \\\\ 24 \\\\ 13 \\\\ 12 \\\\ 12 \\\\ 12 \\\\ 0\\end{array}",
    ),
    ("U=(A SMALLUNION B) SMALLINTER C", "U=(A\\cup B)\\cap C"),
    ("2 times 5", "2\\times5"),
    ("3.14 + 2.5", "3.14+2.5"),
    ("x=1,y=2", "x=1,y=2"),
    ("ab^2 + c_d e", "ab^{2}+c_{d}e"),
    ("1 over 2 sum", "\\frac{1}{2}\\sum"),
    ("a_{1}^{2}", "a_{1}^{2}"),
    ("H_2 O", "H_{2}O"),
    ("E=mc^2", "E=mc^{2}"),
    ("f(x) = x^2 + 1", "f(x)=x^{2}+1"),
    ("x    y", "xy"),
    ("x\u{9}y", "xy"),
    (
        "matrix{a & b # c & d #}",
        "\\begin{matrix}a & b \\\\ c & d\\end{matrix}",
    ),
    ("matrix{}", "\\begin{matrix}{}\\end{matrix}"),
    ("cases{}", "\\begin{cases}{}\\end{cases}"),
    (
        "pile{a & b # c}",
        "\\begin{array}{cc}a & b \\\\ c\\end{array}",
    ),
    ("eqalign{}", "\\begin{aligned}{}\\end{aligned}"),
    (
        "LEFT ( matrix{a & b # c & d} RIGHT )",
        "\\left(\\begin{matrix}a & b \\\\ c & d\\end{matrix}\\right)",
    ),
    ("sqrt {sqrt x}", "\\sqrt{\\sqrt{x}}"),
    ("x^{y^{z}}", "x^{y^{z}}"),
    ("a_{b_{c}}", "a_{b_{c}}"),
    ("{a+b}^2", "{a+b}^{2}"),
    ("(a+b)^2", "(a+b)^{2}"),
    ("sum_{i=1}^{n} {i^2}", "\\sum\\limits_{i=1}^{n}{i^{2}}"),
    ("{rm sin} x", "{\\mathrm{\\sin}}x"),
    ("rm {a b} c", "\\mathrm{{ab}c}"),
    ("bold {a} it b", "\\mathbf{{a}}b"),
    (
        "\"a\\b{c}d$e^f~g\"",
        "\\text{a}\\backslash\\text{b\\{c\\}d\\$e}\\hat{}\\text{f}\\tilde{}\\text{g}",
    ),
    ("\"\u{111}\u{e9}\" a", "\\text{\u{111}\u{e9}}a"),
    ("a \u{d7} b \u{2264} c", "a\u{d7}b\u{2264}c"),
    ("\u{4e2d}\u{6587} x", "\\text{\u{4e2d}\u{6587}}x"),
    ("rm x it y bold z", "\\mathrm{x}y\\mathbf{z}"),
    ("alpha_1 beta^2", "\\alpha_{1}\\beta^{2}"),
    ("sin^2 x + cos^2 x = 1", "\\sin^{2}x+\\cos^{2}x=1"),
    (
        "lim_{n -> inf} (1 + 1 over n)^n = e",
        "\\lim\\limits_{n\\rightarrow\\infty}(1+\\frac{1}{n})^{n}=e",
    ),
    (
        "int_{-inf}^{inf} e^{-x^2} dx = sqrt pi",
        "\\int_{-\\infty}^{\\infty}e^{-x^{2}}dx=\\sqrt{\\pi}",
    ),
    (
        "sum_{k=0}^{n} choose",
        "\\binom{\\sum\\limits_{k=0}^{n}}{{}}",
    ),
    ("x ^ 2", "x^{2}"),
    ("x_ 1", "x_{1}"),
    ("x sub 1 sup 2", "x_{1}^{2}"),
    ("NOT =", "{\\not=}"),
    ("Not in", "{\\not\\in}"),
    (
        "Alpha Beta Gamma Delta Epsilon Zeta Eta Theta Iota Kappa Lambda Mu Nu Xi Omicron Pi Rho Sigma Tau Upsilon Phi Chi Psi Omega",
        "\\mathrm{A}\\mathrm{B}\\Gamma\\Delta\\mathrm{E}\\mathrm{Z}\\mathrm{H}\\Theta\\mathrm{I}\\mathrm{K}\\Lambda\\mathrm{M}\\mathrm{N}\\Xi\\mathrm{O}\\Pi\\mathrm{P}\\Sigma\\mathrm{T}\\Upsilon\\Phi\\mathrm{X}\\Psi\\Omega",
    ),
    (
        "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega",
        "\\alpha\\beta\\gamma\\delta\\epsilon\\zeta\\eta\\theta\\iota\\kappa\\lambda\\mu\\nu\\xi o\\pi\\rho\\sigma\\tau\\upsilon\\phi\\chi\\psi\\omega",
    ),
    ("DOT x", "\\dot{x}"),
    ("Sum Prod Int", "\\sum\\prod\\int"),
    ("VERT vert", "\\||"),
    (
        "UPARROW uparrow DOWNARROW downarrow UDARROW udarrow LRARROW lrarrow",
        "\\Uparrow\\uparrow\\Downarrow\\downarrow\\Updownarrow\\updownarrow\\Leftrightarrow\\leftrightarrow",
    ),
    (
        "nwarrow nearrow swarrow searrow hookleft hookright mapsto",
        "\\nwarrow\\nearrow\\swarrow\\searrow\\hookleftarrow\\hookrightarrow\\mapsto",
    ),
    (
        "oplus ominus otimes odot oslash vee wedge sqcap sqcup uplus",
        "\\oplus\\ominus\\otimes\\odot\\oslash\\vee\\wedge\\sqcap\\sqcup\\uplus",
    ),
    (
        "sqsubset sqsupset sqsubseteq sqsupseteq owns prec succ ll gg",
        "\\sqsubset\\sqsupset\\sqsubseteq\\sqsupseteq\\ni\\prec\\succ\\ll\\gg",
    ),
    (
        "asymp doteq image reimage dsum lnot xor",
        "\\asymp\\doteq\\fallingdotseq\\risingdotseq\\dotplus\\neg\\oplus",
    ),
    (
        "rtangle msangle sangle triangled diamond dagger ddagger",
        "\\llcorner\\measuredangle\\sphericalangle\\triangledown\\diamond\\dagger\\ddagger",
    ),
    (
        "imath jmath ohm ell liter wp imag angstrom",
        "\\imath\\jmath\\Omega\\ell\\ell\\wp\\Im\\mathring{A}",
    ),
    (
        "vdash bot top models laplace centigrade fahrenheit lslant rslant",
        "\\vdash\\bot\\top\\models\\mathcal{L}{}^{\\circ}\\mathrm{C}{}^{\\circ}\\mathrm{F}/\\backslash",
    ),
    (
        "lbrace rbrace lfloor rfloor lceil rceil langle rangle",
        "\\{\\}\\lfloor\\rfloor\\lceil\\rceil\\langle\\rangle",
    ),
    (
        "cosec arc asin acos atan mod lcm hom ker arg dim Pr if for and",
        "\\operatorname{cosec}\\operatorname{arc}\\operatorname{asin}\\operatorname{acos}\\operatorname{atan}\\operatorname{mod}\\operatorname{lcm}\\hom\\ker\\arg\\dim\\Pr\\mathrm{if}\\mathrm{for}\\mathrm{and}",
    ),
    (
        "Exp exp Lim lim max min det gcd lg ln log",
        "\\operatorname{Exp}\\exp\\operatorname*{Lim}\\lim\\max\\min\\det\\gcd\\lg\\ln\\log",
    ),
    ("a sup {2} b", "a^{2}b"),
    ("COLOR {300,0,x} {3}", "{3}"),
    (
        "COLOR {1,2,3} {a over b}",
        "\\textcolor{#010203}{\\frac{a}{b}}",
    ),
];

const REAL_SCRIPTS: &[(&str, &str)] = &[
    (
        "(a+b) ^{2} =a ^{2} +2ab+b ^{2}",
        "(a+b)^{2}=a^{2}+2ab+b^{2}",
    ),
    (
        "{\"123\"} over {123 sqrt {3466}} sum _{34} ^{12}",
        "\\frac{\\text{123}}{123\\sqrt{3466}}\\sum\\limits_{34}^{12}",
    ),
    (
        "x = {-b +- sqrt {b^2 - 4ac}} over {2a}",
        "x=\\frac{-b\\pm\\sqrt{b^{2}-4ac}}{2a}",
    ),
    (
        "10a^3 over b^2 times ~\u{25a1} ~\u{f7} b^3 over 2a =( 2a^2 over b )^3",
        "\\frac{10a^{3}}{b^{2}}\\times\\;\u{25a1}\\;\u{f7}\\frac{b^{3}}{2a}=(\\frac{2a^{2}}{b})^{3}",
    ),
    (
        "`(A UNION B)^C` =` A^C INTER B^C",
        "\\,(A\\bigcup B)^{C}\\,=\\,A^{C}\\bigcap B^{C}",
    ),
    (
        "int from 0 to 3 `^3sqrt{x^2 +1}dx",
        "\\int_{0}^{3}\\sqrt[3]{x^{2}+1}dx",
    ),
    (
        "lim_N->inf 1 over N sum_n=1^N",
        "\\lim\\limits_{N\\rightarrow\\infty}\\frac{1}{N}\\sum\\limits_{n=1}^{N}",
    ),
    (
        "LEFT(SUM_k=1^n 1 over 2^k right)",
        "\\left(\\sum\\limits_{k=1}^{n}\\frac{1}{2^{k}}\\right)",
    ),
];

fn latex(script: &str) -> String {
    equation_to_latex(script).unwrap_or_default()
}

fn well_formed(tex: &str) -> Result<(), String> {
    let chars: Vec<char> = tex.chars().collect();
    let mut depth = 0usize;
    let (mut lefts, mut rights, mut begins, mut ends) = (0, 0, 0, 0);
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                let mut j = i + 1;
                while chars.get(j).is_some_and(char::is_ascii_alphabetic) {
                    j += 1;
                }
                if j == i + 1 {
                    j += 1;
                }
                let word: String = chars[i + 1..j.min(chars.len())].iter().collect();
                match word.as_str() {
                    "left" => lefts += 1,
                    "right" => rights += 1,
                    "begin" => begins += 1,
                    "end" => ends += 1,
                    _ => {}
                }
                i = j;
                continue;
            }
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1).ok_or("extra close brace")?;
            }
            '^' | '_' => {
                let before = i.checked_sub(1).map(|k| chars[k]);
                let escaped = i.checked_sub(2).is_some_and(|k| chars[k] == '\\');
                let after = chars.get(i + 1).copied();
                if !escaped && matches!(before, None | Some('{' | '^' | '_')) {
                    return Err(format!("script without base at {i}"));
                }
                if matches!(after, None | Some('}' | '^' | '_')) {
                    return Err(format!("script without operand at {i}"));
                }
            }
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return Err("unclosed brace".to_string());
    }
    if lefts != rights || begins != ends {
        return Err("unbalanced left/right or begin/end".to_string());
    }
    if tex.contains("\\frac{}") || tex.contains("\\sqrt{}") {
        return Err("empty argument".to_string());
    }
    Ok(())
}

fn assert_well_formed(script: &str) {
    let tex = latex(script);
    assert!(!tex.is_empty(), "empty output for {script:?}");
    if let Err(reason) = well_formed(&tex) {
        panic!("{reason} in {tex:?} from {script:?}");
    }
}

fn work_of(script: &str) -> u64 {
    crate::work::measure(|| equation_to_latex(script)).1
}

fn assert_linear(make: impl Fn(usize) -> String) {
    let small = work_of(&make(1000));
    let large = work_of(&make(4000));
    assert!(small > 0, "no work counted");
    assert!(
        large <= 5 * small + 1000,
        "work grew from {small} to {large}"
    );
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

#[test]
fn every_case_converts_as_recorded() {
    let mut failures = Vec::new();
    for (script, expected) in CASES {
        let actual = latex(script);
        if actual != *expected {
            failures.push(format!(
                "{script:?}\n  want {expected:?}\n  got  {actual:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_case_is_well_formed() {
    for (script, _) in CASES {
        assert_well_formed(script);
    }
}

#[test]
fn real_scripts_convert_as_recorded() {
    for (script, expected) in REAL_SCRIPTS {
        assert_eq!(latex(script), *expected, "{script:?}");
    }
}

#[test]
fn an_empty_script_has_no_equation() {
    assert_eq!(equation_to_latex(""), None);
    assert_eq!(equation_to_latex(" \t\r\n "), None);
}

#[test]
fn a_script_with_content_always_has_output() {
    for script in ["}", "rm", "~", "`", "{}", "\"", "#", "&"] {
        assert!(equation_to_latex(script).is_some(), "{script:?}");
    }
}

#[test]
fn line_breaks_and_tabs_only_separate_terms() {
    assert_eq!(latex("a\nb"), "ab");
    assert_eq!(latex("1 over\r\n2"), "\\frac{1}{2}");
    assert_eq!(latex("x\t^2"), "x^{2}");
}

#[test]
fn over_takes_the_glued_terms_on_both_sides() {
    assert_eq!(latex("a+b over c"), "\\frac{a+b}{c}");
    assert_eq!(latex("a + b over c"), "a+\\frac{b}{c}");
    assert_eq!(latex("a over b+c"), "\\frac{a}{b+c}");
    assert_eq!(latex("a over b + c"), "\\frac{a}{b}+c");
    assert_eq!(latex("{a+b} over {c d}"), "\\frac{a+b}{cd}");
}

#[test]
fn a_chained_over_nests_to_the_left() {
    assert_eq!(latex("a over b over c"), "\\frac{\\frac{a}{b}}{c}");
}

#[test]
fn a_script_takes_the_term_after_it() {
    assert_eq!(latex("H_2O"), "H_{2O}");
    assert_eq!(latex("H_2 O"), "H_{2}O");
    assert_eq!(latex("e^-x"), "e^{-x}");
    assert_eq!(latex("sum_n=1^N"), "\\sum\\limits_{n=1}^{N}");
}

#[test]
fn a_second_script_of_the_same_kind_groups_the_first() {
    assert_eq!(latex("x^a^b"), "{x^{a}}^{b}");
    assert_eq!(latex("x_a_b"), "{x_{a}}_{b}");
}

#[test]
fn a_script_without_a_base_gets_an_empty_group() {
    assert_eq!(latex("^2"), "{{}}^{2}");
    assert_eq!(latex("_a"), "{{}}_{a}");
    assert_eq!(latex("x^"), "x^{{}}");
}

#[test]
fn commands_are_case_insensitive() {
    assert_eq!(latex("a OVER b"), latex("a over b"));
    assert_eq!(latex("SQRT x"), latex("sqrt x"));
    assert_eq!(latex("Sqrt x"), "\\sqrt{x}");
    assert_eq!(latex("Matrix{a#b}"), latex("matrix{a#b}"));
    assert_eq!(latex("SIN x"), latex("sin x"));
}

#[test]
fn greek_case_follows_the_first_letter() {
    assert_eq!(latex("alpha"), "\\alpha");
    assert_eq!(latex("Alpha"), "\\mathrm{A}");
    assert_eq!(latex("ALPHA"), "\\mathrm{A}");
    assert_eq!(latex("gamma Gamma GAMMA"), "\\gamma\\Gamma\\Gamma");
}

#[test]
fn lim_and_exp_keep_their_case() {
    assert_eq!(latex("lim_x"), "\\lim\\limits_{x}");
    assert_eq!(latex("Lim_x"), "\\operatorname*{Lim}_{x}");
    assert_eq!(latex("exp"), "\\exp");
    assert_eq!(latex("Exp"), "\\operatorname{Exp}");
}

#[test]
fn arrows_are_double_when_written_in_capitals() {
    assert_eq!(latex("rarrow"), "\\rightarrow");
    assert_eq!(latex("RARROW"), "\\Rightarrow");
    assert_eq!(latex("lrarrow LRARROW"), "\\leftrightarrow\\Leftrightarrow");
}

#[test]
fn unknown_words_stay_variables() {
    assert_eq!(latex("abc"), "abc");
    assert_eq!(latex("xsin"), "xsin");
    assert_eq!(latex("xyz^2"), "xyz^{2}");
}

#[test]
fn latex_specials_are_escaped_in_math() {
    assert_eq!(latex("$ % @"), "\\$\\%@");
    assert_eq!(latex("\\"), "\\backslash");
    assert_eq!(latex("a & b"), "a\\;b");
}

#[test]
fn quoted_text_escapes_latex_specials() {
    assert_eq!(latex("\"50% & #1_a\""), "\\text{50\\% \\& \\#1\\_a}");
    assert_eq!(latex("\"{x}\""), "\\text{\\{x\\}}");
    assert_eq!(latex("\"a^b\""), "\\text{a}\\hat{}\\text{b}");
    assert_eq!(latex("\"a\\b\""), "\\text{a}\\backslash\\text{b}");
}

#[test]
fn unicode_passes_through() {
    assert_eq!(latex("a \u{d7} b \u{2264} c"), "a\u{d7}b\u{2264}c");
    assert_eq!(latex("\u{c911}\u{bb38} x"), "\\text{\u{c911}\u{bb38}}x");
    assert_eq!(latex("\u{e9}"), "\u{e9}");
}

#[test]
fn combining_marks_are_dropped() {
    assert_eq!(latex("alpha\u{301}"), "\\alpha");
}

#[test]
fn an_unmatched_left_is_closed() {
    assert_eq!(latex("LEFT ( x"), "\\left(x\\right.");
    assert_eq!(latex("{LEFT ( x} y"), "{\\left(x\\right.}y");
}

#[test]
fn an_unmatched_right_is_a_plain_delimiter() {
    assert_eq!(latex("x RIGHT )"), "x)");
    assert_eq!(latex("x RIGHT ."), "x");
}

#[test]
fn nested_left_right_pair_up() {
    assert_eq!(
        latex("LEFT ( LEFT [ x RIGHT ] RIGHT )"),
        "\\left(\\left[x\\right]\\right)"
    );
}

#[test]
fn every_bracket_kind_is_accepted() {
    assert_eq!(latex("LEFT lbrace x RIGHT rbrace"), "\\left\\{x\\right\\}");
    assert_eq!(latex("LEFT | x RIGHT |"), "\\left|x\\right|");
    assert_eq!(latex("LEFT || x RIGHT ||"), "\\left\\|x\\right\\|");
    assert_eq!(latex("LEFT < x RIGHT >"), "\\left\\langle x\\right\\rangle");
    assert_eq!(
        latex("LEFT lfloor x RIGHT rfloor"),
        "\\left\\lfloor x\\right\\rfloor"
    );
    assert_eq!(
        latex("LEFT lceil x RIGHT rceil"),
        "\\left\\lceil x\\right\\rceil"
    );
    assert_eq!(latex("LEFT . x RIGHT )"), "\\left.x\\right)");
}

#[test]
fn a_matrix_ends_with_its_last_row() {
    assert_eq!(
        latex("matrix{a & b # c & d #}"),
        "\\begin{matrix}a & b \\\\ c & d\\end{matrix}"
    );
    assert_eq!(latex("matrix{}"), "\\begin{matrix}{}\\end{matrix}");
}

#[test]
fn a_row_break_never_swallows_a_following_bracket() {
    assert_eq!(latex("a # [b]"), "a\\\\{}[b]");
    assert_eq!(
        latex("matrix{a # [b]}"),
        "\\begin{matrix}a \\\\ {}[b]\\end{matrix}"
    );
}

#[test]
fn a_root_index_written_as_a_script_before_sqrt_is_kept() {
    assert_eq!(latex("`^3sqrt x"), "\\sqrt[3]{x}");
    assert_eq!(latex("a ^3sqrt x"), "a^{3}\\sqrt{x}");
}

#[test]
fn font_switches_last_until_changed() {
    assert_eq!(latex("rm a b it c"), "\\mathrm{ab}c");
    assert_eq!(latex("bold a rm b"), "\\mathbf{a}\\mathrm{b}");
    assert_eq!(latex("rm"), "{}");
}

#[test]
fn colors_clamp_to_a_byte() {
    assert_eq!(latex("COLOR {300,0,1} {x}"), "\\textcolor{#ff0001}{x}");
    assert_eq!(latex("COLOR {1,2} {x}"), "{x}");
}

#[test]
fn the_output_is_well_formed_for_degenerate_scripts() {
    for script in [
        "{",
        "}",
        "{{{",
        "}}}",
        "^",
        "_",
        "^^",
        "__",
        "^_",
        "_^",
        "x^^",
        "over",
        "a over",
        "over b",
        "sqrt",
        "root",
        "root 3",
        "root 3 of",
        "left",
        "right",
        "left (",
        "right )",
        "matrix",
        "matrix{",
        "matrix{a &",
        "matrix{a #",
        "cases",
        "pile",
        "eqalign",
        "bar",
        "vec",
        "hat",
        "not",
        "bigg",
        "color",
        "rel",
        "buildrel",
        "ladder",
        "longdiv",
        "from",
        "to",
        "lsub",
        "lsup",
        "rm ^2",
        "bold _a",
        "# ^2",
        "& ^2",
        "x ' ' '",
        "' x",
        "\"",
        "\"\"",
        "{\"",
        "a \" b",
        "sum from",
        "sum to",
        "int from 0",
        "x lsup",
        "choose",
        "atop",
        "a atop",
        "binom",
        "left ( matrix{ a & b right )",
        "matrix{ left ( a & b right ) }",
    ] {
        assert_well_formed(script);
    }
}

#[test]
fn random_bytes_never_panic_and_stay_well_formed() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..4000 {
        let length = random.below(160);
        let bytes: Vec<u8> = (0..length).map(|_| random.next() as u8).collect();
        let script = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(tex) = equation_to_latex(&script)
            && let Err(reason) = well_formed(&tex)
        {
            panic!("{reason} in {tex:?} from {script:?}");
        }
    }
}

#[test]
fn random_token_soup_stays_well_formed() {
    const VOCABULARY: &[&str] = &[
        "{", "}", "{", "}", "^", "_", "~", "`", "#", "&", "\"", "'", "(", ")", "[", "]", "<", ">",
        "|", "||", "->", "+-", "over", "atop", "sqrt", "root", "of", "from", "to", "sub", "sup",
        "lsub", "lsup", "left", "right", "matrix", "pmatrix", "cases", "pile", "eqalign", "bar",
        "vec", "hat", "not", "bigg", "color", "rel", "buildrel", "ladder", "longdiv", "rm", "it",
        "bold", "sum", "int", "lim", "Lim", "alpha", "ALPHA", "sin", "choose", "a", "xy", "12",
        "3.5", "$", "%", "\\", "\u{e9}", "\u{c911}", "\u{301}",
    ];
    let mut random = Random(0xD1B5_4A32_D192_ED03);
    for _ in 0..4000 {
        let count = 1 + random.below(40);
        let parts: Vec<&str> = (0..count)
            .map(|_| VOCABULARY[random.below(VOCABULARY.len())])
            .collect();
        let glue = if random.below(3) == 0 { "" } else { " " };
        assert_well_formed(&parts.join(glue));
    }
}

#[test]
fn deep_nesting_is_written_flat_and_stays_well_formed() {
    let depth = 20_000;
    let scripts = [
        format!("{}x{}", "{".repeat(depth), "}".repeat(depth)),
        format!("{}x", "sqrt ".repeat(depth)),
        format!("{}b", "a over ".repeat(depth)),
        format!("{}y", "x^".repeat(depth)),
        format!("{}y{}", "x^{".repeat(depth), "}".repeat(depth)),
        format!("{}x", "left ( ".repeat(depth)),
        format!("{}x", "matrix{".repeat(depth)),
        format!("{}x", "bar ".repeat(depth)),
        format!("{}b{}", "{a over ".repeat(depth), "}".repeat(depth)),
        format!("a{}", "'".repeat(depth)),
        format!("{}x", "root ".repeat(depth)),
        format!("{}x", "color ".repeat(depth)),
        format!("{}x", "rel ".repeat(depth)),
    ];
    for script in &scripts {
        let tex = latex(script);
        assert!(
            tex.len() <= 40 * script.len() + 100,
            "output grew too large"
        );
        if let Err(reason) = well_formed(&tex) {
            panic!("{reason} for a script of {} bytes", script.len());
        }
    }
}

#[test]
fn nesting_up_to_the_limit_is_kept() {
    let script = format!("{}x{}", "{".repeat(30), "}".repeat(30));
    assert_eq!(
        latex(&script),
        format!("{}x{}", "{".repeat(30), "}".repeat(30))
    );
}

#[test]
fn work_grows_linearly_with_long_scripts() {
    assert_linear(|n| "a^2 + b_1 over c sqrt x ".repeat(n));
    assert_linear(|n| "x ".repeat(n));
    assert_linear(|n| "1+".repeat(n) + "1 over 2");
    assert_linear(|n| format!("matrix{{{}}}", "a & b # ".repeat(n)));
    assert_linear(|n| format!("\"{}\"", "ab\\ ".repeat(n)));
    assert_linear(|n| "a over b over ".repeat(n));
    assert_linear(|n| "x^a^b_c ".repeat(n));
    assert_linear(|n| "left ( x right ) ".repeat(n));
    assert_linear(|n| "abcdefghij".repeat(n));
    assert_linear(|n| "rm".repeat(n) + "x");
    assert_linear(|n| "rmbar".repeat(n) + "PQR");
}

#[test]
fn work_grows_linearly_with_deep_scripts() {
    assert_linear(|n| format!("{}x{}", "{".repeat(n), "}".repeat(n)));
    assert_linear(|n| "sqrt ".repeat(n) + "x");
    assert_linear(|n| "a over ".repeat(n) + "b");
    assert_linear(|n| "x^".repeat(n) + "y");
    assert_linear(|n| format!("{}y{}", "x^{".repeat(n), "}".repeat(n)));
    assert_linear(|n| "left ( ".repeat(n) + "x");
    assert_linear(|n| "matrix{".repeat(n) + "x");
    assert_linear(|n| format!("{}b{}", "{a over ".repeat(n), "}".repeat(n)));
    assert_linear(|n| "bar ".repeat(n) + "x");
}

#[test]
fn a_keyword_glued_to_the_word_after_it_is_read_on_its_own() {
    assert_eq!(latex("rmCH_{3}COOH"), "\\mathrm{CH_{3}COOH}");
    assert_eq!(
        latex("rmX LEFT ( its RIGHT )"),
        "\\mathrm{X\\left(\\mathit{s}\\right)}"
    );
    assert_eq!(latex("1-tantheta"), "1-\\tan\\theta");
    assert_eq!(latex("rm`triangleDAE"), "\\mathrm{\\,\\triangle DAE}");
}

#[test]
fn a_group_keeps_the_font_around_it_until_a_font_word_inside_changes_it() {
    assert_eq!(latex("rm X {it s}"), "\\mathrm{X{\\mathit{s}}}");
    assert_eq!(latex("rm X {rm Y}"), "\\mathrm{X{Y}}");
    assert_eq!(latex("bold {rm A} B"), "\\mathbf{{\\mathrm{A}}B}");
    assert_eq!(
        latex("rm root {it n} of x"),
        "\\mathrm{\\sqrt[\\mathit{n}]{x}}"
    );
}

#[test]
fn a_conditional_bar_written_with_the_private_bar_prints_as_a_bar() {
    assert_eq!(
        latex("rm P LEFT ( it A \u{E04D} B RIGHT )"),
        latex("rm P LEFT ( it A | B RIGHT )")
    );
}

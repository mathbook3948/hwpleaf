use std::fs;
use std::path::Path;
use std::path::PathBuf;

const BLESS: &str = "HWPLEAF_BLESS";
const SHOWN_DIFF_LINES: usize = 40;

fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "hwp" || extension == "hwpx")
        {
            files.push(path);
        }
    }
}

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn corpus_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(&corpus_root(), &mut files);
    files.sort();
    files
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn outcome(path: &Path) -> (String, &'static str) {
    let bytes = fs::read(path).unwrap();
    match hwpleaf::to_markdown(&bytes) {
        Ok(markdown) => (markdown, ".md"),
        Err(error) => (format!("{:?}\n", error.kind()), ".error"),
    }
}

fn recorded(path: &Path) -> Option<(String, &'static str)> {
    [".md", ".error"].into_iter().find_map(|suffix| {
        fs::read_to_string(sibling(path, suffix))
            .ok()
            .map(|text| (text, suffix))
    })
}

fn diff(expected: &str, actual: &str) -> String {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let prefix = expected
        .iter()
        .zip(&actual)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = expected[prefix..]
        .iter()
        .rev()
        .zip(actual[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let removed = &expected[prefix..expected.len() - suffix];
    let added = &actual[prefix..actual.len() - suffix];
    let mut lines = vec![format!(
        "@@ line {}: -{} +{} @@",
        prefix + 1,
        removed.len(),
        added.len()
    )];
    lines.extend(removed.iter().map(|line| format!("-{line}")));
    lines.extend(added.iter().map(|line| format!("+{line}")));
    let total = lines.len();
    lines.truncate(SHOWN_DIFF_LINES);
    if total > SHOWN_DIFF_LINES {
        lines.push(format!("... {} more lines", total - SHOWN_DIFF_LINES));
    }
    lines.join("\n")
}

fn bless(path: &Path, text: &str, suffix: &str) {
    for stale in [".md", ".error"] {
        if stale != suffix {
            let _ = fs::remove_file(sibling(path, stale));
        }
    }
    fs::write(sibling(path, suffix), text).unwrap();
}

#[test]
fn every_file_of_the_reference_corpus_reads_as_recorded() {
    let files = corpus_files();
    assert!(files.len() >= 53, "{} files", files.len());
    let blessing = std::env::var_os(BLESS).is_some();
    let mut mismatches = Vec::new();
    for path in &files {
        let (text, suffix) = outcome(path);
        if blessing {
            bless(path, &text, suffix);
            continue;
        }
        match recorded(path) {
            Some((expected, recorded_suffix)) if recorded_suffix == suffix && expected == text => {}
            Some((expected, _)) => {
                mismatches.push(format!("{}\n{}", path.display(), diff(&expected, &text)));
            }
            None => mismatches.push(format!("{}\nno expected file", path.display())),
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} of {} files differ, set {BLESS}=1 to rewrite the expected files after reviewing them\n\n{}",
        mismatches.len(),
        files.len(),
        mismatches.join("\n\n")
    );
}

#[test]
fn every_file_of_the_reference_corpus_has_one_expected_outcome() {
    for path in corpus_files() {
        let recorded = [".md", ".error"]
            .iter()
            .filter(|suffix| sibling(&path, suffix).exists())
            .count();

        assert_eq!(recorded, 1, "{}", path.display());
    }
}

#[test]
fn every_expected_file_belongs_to_a_corpus_file() {
    let mut orphans = Vec::new();
    let root = corpus_root();
    let mut stack = vec![root.clone()];
    while let Some(directory) = stack.pop() {
        let at_root = directory == root;
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if at_root {
                continue;
            }
            let name = path.to_string_lossy().into_owned();
            let source = name
                .strip_suffix(".md")
                .or_else(|| name.strip_suffix(".error"));
            if let Some(source) = source
                && !Path::new(source).exists()
            {
                orphans.push(name);
            }
        }
    }

    assert!(orphans.is_empty(), "{orphans:#?}");
}

fn relative(path: &Path) -> String {
    path.strip_prefix(corpus_root())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

fn classified() -> Vec<(String, String)> {
    let text = fs::read_to_string(corpus_root().join("synthetic.tsv")).unwrap();
    text.lines()
        .map(|line| {
            let (path, reason) = line.split_once('\t').unwrap();
            (path.to_owned(), reason.to_owned())
        })
        .collect()
}

#[test]
fn every_corpus_file_is_classified_as_synthetic_with_a_reason() {
    let mut listed: Vec<String> = Vec::new();
    for (path, reason) in classified() {
        assert!(!reason.trim().is_empty(), "{path} has no reason");
        listed.push(path);
    }
    let mut present: Vec<String> = corpus_files().iter().map(|path| relative(path)).collect();
    listed.sort();
    present.sort();
    assert_eq!(listed, present);
}

fn is_phone_number(word: &str) -> bool {
    let parts: Vec<&str> = word
        .trim_matches(|c: char| !c.is_ascii_digit())
        .split('-')
        .collect();
    parts.len() >= 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        && parts.last().is_some_and(|last| last.len() == 4)
}

fn is_mail_address(word: &str) -> bool {
    word.find('@')
        .is_some_and(|at| at > 0 && word[at..].contains('.'))
}

fn looks_like_personal_data(line: &str) -> bool {
    line.contains("\u{b2f4}\u{b2f9}")
        || line
            .split_whitespace()
            .any(|word| is_phone_number(word) || is_mail_address(word))
}

#[test]
fn no_expected_output_holds_a_phone_number_or_an_address_or_a_contact_person() {
    let mut found = Vec::new();
    for path in corpus_files() {
        for suffix in [".md", ".error"] {
            let Ok(text) = fs::read_to_string(sibling(&path, suffix)) else {
                continue;
            };
            for (number, line) in text.lines().enumerate() {
                if looks_like_personal_data(line) {
                    found.push(format!("{}:{}", path.display(), number + 1));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_MANIFEST: &str = "Cargo.toml";
const CRATES_DIR: &str = "crates";

pub fn field<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    manifest.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        if name.trim() != key {
            return None;
        }
        Some(value.trim().trim_matches('"'))
    })
}

pub fn repository_problems(repository: &str, published: &[String]) -> Vec<String> {
    let repository_name = repository.trim_end_matches('/').rsplit('/').next();
    published
        .iter()
        .filter(|name| repository_name != Some(name.as_str()))
        .map(|name| {
            format!(
                "the workspace repository {repository} does not end in /{name}, so crates.io and docs.rs would link {name} to another repository"
            )
        })
        .collect()
}

pub fn check(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let root = fs::read_to_string(workspace_root.join(ROOT_MANIFEST))?;
    let repository = field(&root, "repository")
        .ok_or("the workspace Cargo.toml sets no repository")?
        .to_owned();
    let mut published = Vec::new();
    for entry in fs::read_dir(workspace_root.join(CRATES_DIR))? {
        let manifest = fs::read_to_string(entry?.path().join("Cargo.toml"))?;
        if field(&manifest, "publish") == Some("false") {
            continue;
        }
        if let Some(name) = field(&manifest, "name") {
            published.push(name.to_owned());
        }
    }
    Ok(repository_problems(&repository, &published))
}

#[cfg(test)]
#[path = "manifest.test.rs"]
mod tests;

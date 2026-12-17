use super::*;

#[test]
fn a_field_is_read_without_quotes() {
    let manifest = "[package]\nname = \"hwpleaf\"\npublish = false\n";
    assert_eq!(field(manifest, "name"), Some("hwpleaf"));
    assert_eq!(field(manifest, "publish"), Some("false"));
    assert_eq!(field(manifest, "version"), None);
}

#[test]
fn a_repository_named_after_the_crate_passes() {
    let published = vec!["hwpleaf".to_owned()];
    assert!(repository_problems("https://github.com/mathbook3948/hwpleaf", &published).is_empty());
}

#[test]
fn a_repository_copied_from_another_crate_fails() {
    let published = vec!["hwpleaf".to_owned()];
    assert_eq!(
        repository_problems("https://github.com/mathbook3948/docxleaf", &published).len(),
        1
    );
}

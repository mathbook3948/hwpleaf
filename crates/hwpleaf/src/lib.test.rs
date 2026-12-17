use super::*;

#[test]
fn bytes_of_another_format_are_not_hwp() {
    let error = to_markdown(b"%PDF-1.7").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotHwp);
}

#[test]
fn a_compound_file_is_recognized() {
    let error = to_markdown(&COMPOUND_FILE).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
}

#[test]
fn a_zip_archive_is_recognized() {
    let error = to_markdown(&ZIP).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
}

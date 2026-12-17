use super::*;
use crate::fixture::Para;
use crate::fixture::Shapes;
use crate::fixture::hwp;
use crate::fixture::paragraphs;

#[test]
fn bytes_of_another_format_are_not_hwp() {
    for bytes in [&b"%PDF-1.7"[..], b"", b"plain text", b"\xD0\xCF\x11"] {
        assert_eq!(to_markdown(bytes).unwrap_err().kind(), ErrorKind::NotHwp);
    }
}

#[test]
fn an_hwp_3_file_is_unsupported_and_the_message_says_so() {
    let error = to_markdown(b"HWP Document File V3.00 \x1a\x01\x02\x03\x04\x05").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
    assert!(error.to_string().contains("3.x"));
}

#[test]
fn a_zip_signature_alone_is_not_an_hwpx_document() {
    assert_eq!(
        to_markdown(b"PK\x03\x04rest").unwrap_err().kind(),
        ErrorKind::NotHwp
    );
}

#[test]
fn a_compound_file_signature_alone_is_damaged() {
    let error = to_markdown(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_document_reads_to_markdown_with_options() {
    let file = hwp(
        &Shapes::plain(),
        &[paragraphs(0, &[Para::new().text("hi")])],
    );
    assert_eq!(to_markdown(&file).unwrap(), "hi\n");
    let options = Options::default().limits(Limits::default());
    assert_eq!(to_markdown_with(&file, &options).unwrap(), "hi\n");
    let small = Limits {
        max_stream_bytes: 10,
        ..Limits::default()
    };
    let error = to_markdown_with(&file, &Options::default().limits(small)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_distribution_document_gives_the_same_markdown_as_a_plain_one() {
    let section = paragraphs(0, &[Para::new().text("first"), Para::new().text("second")]);
    let info = crate::fixture::doc_info(&Shapes::plain());
    let plain = crate::fixture::hwp_with(0, &info, std::slice::from_ref(&section));
    for attributes in [1 << 2, (1 << 2) | 1] {
        let file = crate::fixture::hwp_with(attributes, &info, std::slice::from_ref(&section));
        assert_eq!(to_markdown(&file).unwrap(), to_markdown(&plain).unwrap());
    }
}

#[test]
fn a_document_with_a_password_or_drm_stays_unsupported_even_as_a_distribution_document() {
    let section = paragraphs(0, &[Para::new().text("x")]);
    let info = crate::fixture::doc_info(&Shapes::plain());
    for attributes in [(1 << 2) | (1 << 1), (1 << 2) | (1 << 4)] {
        let file = crate::fixture::hwp_with(attributes, &info, std::slice::from_ref(&section));
        assert_eq!(
            to_markdown(&file).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
    }
}

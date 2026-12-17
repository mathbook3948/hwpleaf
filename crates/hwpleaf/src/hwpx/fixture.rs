use miniz_oxide::deflate::compress_to_vec;

use crate::zip::crc32;

pub(crate) const PARAGRAPH: &str = "http://www.hancom.co.kr/hwpml/2011/paragraph";
pub(crate) const SECTION: &str = "http://www.hancom.co.kr/hwpml/2011/section";
pub(crate) const HEAD: &str = "http://www.hancom.co.kr/hwpml/2011/head";
pub(crate) const CORE: &str = "http://www.hancom.co.kr/hwpml/2011/core";

pub(crate) fn zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let (method, stored) = if deflate {
            (8u16, compress_to_vec(data, 6))
        } else {
            (0u16, data.to_vec())
        };
        let crc = crc32(data);
        let offset = u32::try_from(archive.len()).unwrap();
        let name_length = u16::try_from(name.len()).unwrap();
        let compressed = u32::try_from(stored.len()).unwrap();
        let uncompressed = u32::try_from(data.len()).unwrap();
        archive.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        archive.extend_from_slice(&20u16.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&method.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&0x21u16.to_le_bytes());
        archive.extend_from_slice(&crc.to_le_bytes());
        archive.extend_from_slice(&compressed.to_le_bytes());
        archive.extend_from_slice(&uncompressed.to_le_bytes());
        archive.extend_from_slice(&name_length.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(name.as_bytes());
        archive.extend_from_slice(&stored);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&compressed.to_le_bytes());
        central.extend_from_slice(&uncompressed.to_le_bytes());
        central.extend_from_slice(&name_length.to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = u32::try_from(archive.len()).unwrap();
    let central_size = u32::try_from(central.len()).unwrap();
    let count = u16::try_from(entries.len()).unwrap();
    archive.extend_from_slice(&central);
    archive.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    archive.extend_from_slice(&[0; 4]);
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&central_size.to_le_bytes());
    archive.extend_from_slice(&central_offset.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive
}

pub(crate) fn namespaces() -> String {
    format!(
        "xmlns:hp=\"{PARAGRAPH}\" xmlns:hs=\"{SECTION}\" xmlns:hh=\"{HEAD}\" xmlns:hc=\"{CORE}\""
    )
}

/// The header of the fixtures: character shapes 0 plain, 1 bold, 2 italic, 3 underline,
/// 4 strikethrough, 5 superscript, 6 subscript; paragraph shapes 0 plain, 1 outline level 0,
/// 2 outline level 1, 3 numbered level 0 of numbering 1, 4 bullet 1, 5 page break before,
/// 6 numbered level 1, 7 outline level 8 inside a switch; styles 0 plain and 1 named `Outline 3`.
pub(crate) fn header() -> String {
    let mut chars = String::new();
    for extra in [
        "",
        "<hh:bold/>",
        "<hh:italic/>",
        "<hh:underline type=\"BOTTOM\" shape=\"SOLID\"/>",
        "<hh:strikeout shape=\"SOLID\"/>",
        "<hh:supscript/>",
        "<hh:subscript/>",
    ] {
        let id = chars.matches("<hh:charPr").count();
        chars.push_str(&format!(
            "<hh:charPr id=\"{id}\"><hh:fontRef hangul=\"0\"/>{extra}</hh:charPr>"
        ));
    }
    let heading = |id: usize, kind: &str, id_ref: u32, level: u32, extra: &str| {
        format!(
            "<hh:paraPr id=\"{id}\"><hh:heading type=\"{kind}\" idRef=\"{id_ref}\" level=\"{level}\"/>{extra}</hh:paraPr>"
        )
    };
    let paras = [
        heading(0, "NONE", 0, 0, ""),
        heading(1, "OUTLINE", 0, 0, ""),
        heading(2, "OUTLINE", 0, 1, ""),
        heading(3, "NUMBER", 1, 0, ""),
        heading(4, "BULLET", 1, 0, ""),
        heading(5, "NONE", 0, 0, "<hh:breakSetting pageBreakBefore=\"1\"/>"),
        heading(6, "NUMBER", 1, 1, ""),
        "<hh:paraPr id=\"7\"><hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/paragraph\"><hh:heading type=\"OUTLINE\" idRef=\"0\" level=\"8\"/></hp:case><hp:default><hh:heading type=\"NONE\" idRef=\"0\" level=\"0\"/></hp:default></hp:switch></hh:paraPr>".to_string(),
    ]
    .concat();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><hh:head {ns}><hh:refList>\
<hh:fontfaces><hh:fontface lang=\"HANGUL\"><hh:font id=\"0\" face=\"Batang\"/></hh:fontface></hh:fontfaces>\
<hh:charProperties>{chars}</hh:charProperties>\
<hh:numberings><hh:numbering id=\"1\" start=\"0\">\
<hh:paraHead start=\"1\" level=\"1\" numFormat=\"DIGIT\">^1.</hh:paraHead>\
<hh:paraHead start=\"1\" level=\"2\" numFormat=\"HANGUL_SYLLABLE\">^2.</hh:paraHead>\
</hh:numbering></hh:numberings>\
<hh:bullets><hh:bullet id=\"1\" char=\"o\"/></hh:bullets>\
<hh:paraProperties>{paras}</hh:paraProperties>\
<hh:styles><hh:style id=\"0\" name=\"Normal\" engName=\"Normal\" paraPrIDRef=\"0\" charPrIDRef=\"0\"/>\
<hh:style id=\"1\" name=\"Outline 3\" engName=\"Outline 3\" paraPrIDRef=\"0\" charPrIDRef=\"0\"/></hh:styles>\
</hh:refList></hh:head>",
        ns = namespaces()
    )
}

pub(crate) fn section(body: &str) -> String {
    section_with(body, "")
}

pub(crate) fn section_with(body: &str, first_run: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><hs:sec {ns}>{first}{body}</hs:sec>",
        ns = namespaces(),
        first = if first_run.is_empty() {
            String::new()
        } else {
            format!("<hp:p><hp:run>{first_run}</hp:run></hp:p>")
        }
    )
}

pub(crate) fn p(content: &str) -> String {
    format!("<hp:p paraPrIDRef=\"0\" styleIDRef=\"0\">{content}</hp:p>")
}

pub(crate) fn pid(id: u32, content: &str) -> String {
    format!("<hp:p id=\"{id}\" paraPrIDRef=\"0\" styleIDRef=\"0\">{content}</hp:p>")
}

pub(crate) fn pp(para: u32, content: &str) -> String {
    format!("<hp:p paraPrIDRef=\"{para}\" styleIDRef=\"0\">{content}</hp:p>")
}

pub(crate) fn run(shape: u32, content: &str) -> String {
    format!("<hp:run charPrIDRef=\"{shape}\">{content}</hp:run>")
}

pub(crate) fn t(text: &str) -> String {
    format!("<hp:t>{text}</hp:t>")
}

pub(crate) fn text(text: &str) -> String {
    p(&run(0, &t(text)))
}

pub(crate) fn sub_list(paragraphs: &str) -> String {
    format!("<hp:subList>{paragraphs}</hp:subList>")
}

pub(crate) fn cell(col: u32, row: u32, col_span: u32, row_span: u32, text_in: &str) -> String {
    format!(
        "<hp:tc>{list}<hp:cellAddr colAddr=\"{col}\" rowAddr=\"{row}\"/><hp:cellSpan colSpan=\"{col_span}\" rowSpan=\"{row_span}\"/></hp:tc>",
        list = sub_list(&text(text_in))
    )
}

pub(crate) fn table(rows: &[Vec<String>]) -> String {
    let body: String = rows
        .iter()
        .map(|row| format!("<hp:tr>{}</hp:tr>", row.concat()))
        .collect();
    format!(
        "<hp:tbl rowCnt=\"{}\" colCnt=\"1\">{body}</hp:tbl>",
        rows.len()
    )
}

pub(crate) const CONTAINER: &str = "<?xml version=\"1.0\"?><ocf:container xmlns:ocf=\"urn:oasis:names:tc:opendocument:xmlns:container\"><ocf:rootfiles><ocf:rootfile full-path=\"Contents/content.hpf\" media-type=\"application/hwpml-package+xml\"/></ocf:rootfiles></ocf:container>";

pub(crate) fn content_hpf(sections: usize, extra_items: &str) -> String {
    let mut items = String::from(
        "<opf:item id=\"header\" href=\"Contents/header.xml\" media-type=\"application/xml\"/>",
    );
    let mut spine = String::from("<opf:itemref idref=\"header\"/>");
    for index in 0..sections {
        items.push_str(&format!(
            "<opf:item id=\"section{index}\" href=\"Contents/section{index}.xml\" media-type=\"application/xml\"/>"
        ));
        spine.push_str(&format!("<opf:itemref idref=\"section{index}\"/>"));
    }
    format!(
        "<?xml version=\"1.0\"?><opf:package xmlns:opf=\"http://www.idpf.org/2007/opf/\"><opf:manifest>{items}{extra_items}</opf:manifest><opf:spine>{spine}</opf:spine></opf:package>"
    )
}

pub(crate) fn package(
    header: &str,
    sections: &[String],
    extra_items: &str,
    extra: &[(&str, &[u8])],
) -> Vec<u8> {
    package_with(header, sections, extra_items, extra, true)
}

pub(crate) fn package_with(
    header: &str,
    sections: &[String],
    extra_items: &str,
    extra: &[(&str, &[u8])],
    deflate: bool,
) -> Vec<u8> {
    let hpf = content_hpf(sections.len(), extra_items);
    let names: Vec<String> = (0..sections.len())
        .map(|index| format!("Contents/section{index}.xml"))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("mimetype", b"application/hwp+zip"),
        ("META-INF/container.xml", CONTAINER.as_bytes()),
        ("Contents/content.hpf", hpf.as_bytes()),
        ("Contents/header.xml", header.as_bytes()),
    ];
    for (name, body) in names.iter().zip(sections) {
        entries.push((name, body.as_bytes()));
    }
    entries.extend_from_slice(extra);
    zip(&entries, deflate)
}

pub(crate) fn hwpx(sections: &[String]) -> Vec<u8> {
    package(&header(), sections, "", &[])
}

pub(crate) fn one(body: &str) -> Vec<u8> {
    hwpx(&[section(body)])
}

pub(crate) fn markdown(body: &str) -> String {
    crate::to_markdown(&one(body)).unwrap()
}

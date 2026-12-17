use crate::source::Control;

const PUSH_BUTTON: u32 = u32::from_be_bytes(*b"+pbt");
const CHECK_BOX: u32 = u32::from_be_bytes(*b"+cbt");
const COMBO_BOX: u32 = u32::from_be_bytes(*b"+cob");
const RADIO_BUTTON: u32 = u32::from_be_bytes(*b"+rbt");
const EDIT_BOX: u32 = u32::from_be_bytes(*b"+edt");

pub(crate) fn control(kind: u32, properties: &str) -> Option<Control> {
    let (caption, text, value) = scan(properties);
    match kind {
        PUSH_BUTTON => Some(Control::Form {
            checked: None,
            text: caption,
        }),
        CHECK_BOX | RADIO_BUTTON => Some(Control::Form {
            checked: Some(value == Some(1)),
            text: caption,
        }),
        COMBO_BOX | EDIT_BOX => Some(Control::Form {
            checked: None,
            text,
        }),
        _ => None,
    }
}

fn scan(properties: &str) -> (String, String, Option<i64>) {
    let mut caption = String::new();
    let mut text = String::new();
    let mut value = None;
    let mut rest = properties;
    while let Some((key, after_key)) = rest.trim_start().split_once(':') {
        crate::work::add(1);
        let Some((kind, after_kind)) = after_key.split_once(':') else {
            break;
        };
        match kind {
            "wstring" => {
                let Some((count, body)) = after_kind.split_once(':') else {
                    break;
                };
                let count: usize = count.parse().unwrap_or(0);
                let end = body
                    .char_indices()
                    .nth(count)
                    .map_or(body.len(), |(at, _)| at);
                let (content, next) = body.split_at(end);
                match key {
                    "Caption" if caption.is_empty() => caption = content.trim().to_string(),
                    "Text" if text.is_empty() => text = content.trim().to_string(),
                    _ => {}
                }
                rest = next;
            }
            "set" => {
                rest = after_kind.split_once(':').map_or("", |(_, next)| next);
            }
            _ => {
                let end = after_kind.find(' ').unwrap_or(after_kind.len());
                let (content, next) = after_kind.split_at(end);
                if key == "Value" && value.is_none() {
                    value = content.parse::<i64>().ok();
                }
                rest = next;
            }
        }
    }
    (caption, text, value)
}

#[cfg(test)]
#[path = "form.test.rs"]
mod tests;

use super::control;
use crate::source::Control;

const CHECK: u32 = u32::from_be_bytes(*b"+cbt");
const EDIT: u32 = u32::from_be_bytes(*b"+edt");
const COMBO: u32 = u32::from_be_bytes(*b"+cob");
const BUTTON: u32 = u32::from_be_bytes(*b"+pbt");

fn form(kind: u32, properties: &str) -> (Option<bool>, String) {
    match control(kind, properties) {
        Some(Control::Form { checked, text }) => (checked, text),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_check_box_is_checked_by_its_value_and_shows_its_caption() {
    let set = "CommonSet:set:216:Name:wstring:8:CheckBox ForeColor:int:0  ButtonSet:set:77:Caption:wstring:16:  check this one Value:int:1 TriState:bool:0 ";
    assert_eq!(form(CHECK, set), (Some(true), "check this one".to_string()));
    let off = set.replace("Value:int:1", "Value:int:0");
    assert_eq!(
        form(CHECK, &off),
        (Some(false), "check this one".to_string())
    );
}

#[test]
fn an_edit_box_shows_its_text_with_spaces_and_colons() {
    let set = "CommonSet:set:211:Name:wstring:4:Edit  EditSet:set:172:Text:wstring:6:ab: 10 MultiLine:bool:0 ";
    assert_eq!(form(EDIT, set), (None, "ab: 10".to_string()));
}

#[test]
fn a_combo_box_shows_its_text_and_a_button_its_caption() {
    let combo = "ComboBoxSet:set:72:ListBoxRows:int:10 Text:wstring:3:abc ListBoxWidth:int:0 ";
    assert_eq!(form(COMBO, combo), (None, "abc".to_string()));
    let button = "ButtonSet:set:24:Caption:wstring:2:go ";
    assert_eq!(form(BUTTON, button), (None, "go".to_string()));
}

#[test]
fn a_property_string_that_breaks_off_gives_what_was_read() {
    assert_eq!(
        form(EDIT, "EditSet:set:9:Text:wstring:99:short"),
        (None, "short".to_string())
    );
    assert_eq!(form(EDIT, "Text:wstring"), (None, String::new()));
    assert_eq!(form(CHECK, ""), (Some(false), String::new()));
}

#[test]
fn an_unknown_control_gives_nothing() {
    assert!(control(u32::from_be_bytes(*b"+zzz"), "Caption:wstring:1:a").is_none());
}

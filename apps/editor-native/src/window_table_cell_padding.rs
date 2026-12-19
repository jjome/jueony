//! 안 여백 typed as four lengths, for the review commands that take them as text.
use crate::page_setup_dialog::parse_mm;

pub(super) fn parse_padding(value: &str) -> Option<Option<[i16; 4]>> {
    if value.trim().is_empty() {
        return Some(None);
    }
    let mut fields = value.split(',');
    let mut margins = [0; 4];
    for margin in &mut margins {
        let field = fields.next()?.trim();
        let parsed = parse_mm(field)?.0;
        if field.parse::<f64>().ok()? > 100.0 {
            return None;
        }
        *margin = i16::try_from(parsed).ok().filter(|&value| value <= 28346)?;
    }
    fields.next().is_none().then_some(Some(margins))
}

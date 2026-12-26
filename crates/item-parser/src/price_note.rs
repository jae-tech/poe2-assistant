//! The price that the app adds below an item's text, for whoever reads the
//! text elsewhere. The parser leaves it out again.

const RULE: &str = "--------";
const LABEL: &str = "시세: ";

pub fn with_price(raw: &str, price: &str) -> String {
    let end = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let item = without_price(raw).trim_end();
    format!("{item}{end}{RULE}{end}{LABEL}{price}{end}")
}

pub fn without_price(raw: &str) -> &str {
    let text = raw.trim_end();
    let last = text.rfind('\n').map_or(0, |i| i + 1);
    let (before, line) = text.split_at(last);
    if !line.starts_with(LABEL) {
        return raw;
    }
    match before.trim_end().strip_suffix(RULE) {
        Some(item) => item.trim_end(),
        None => raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: &str = include_str!("../tests/fixtures/ko/ring_unique_polcirkeln.txt");

    #[test]
    fn a_price_does_not_change_the_item() {
        for raw in [RING.to_owned(), RING.replace('\n', "\r\n")] {
            let priced = with_price(&raw, "약 3 엑잘티드 오브 (poe.ninja)");
            assert!(priced.contains("시세: 약 3 엑잘티드 오브"));
            assert_eq!(without_price(&priced), raw.trim_end());
            assert_eq!(crate::parse(&priced), crate::parse(raw.trim_end()));
        }
    }

    #[test]
    fn a_new_price_takes_the_place_of_the_old_one() {
        let twice = with_price(&with_price(RING, "1"), "2");
        assert_eq!(twice, with_price(RING, "2"));
    }

    #[test]
    fn other_text_stays_as_it_is() {
        for text in [RING, "", "시세: 3", "시세: 3\n--------\n"] {
            assert_eq!(without_price(text), text);
        }
    }
}

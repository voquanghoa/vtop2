//! Fuzzy matching for the full screen Process List's search: a query
//! matches a name when its characters appear in the name in order, ignoring
//! case and spaces ("gch" matches "Google Chrome Helper"). Closer matches
//! rank first: names starting with the query, then names containing it,
//! then the rest.

/// How well `text` matches `query`: `Some(0)` if it starts with the query,
/// `Some(1)` if it contains it, `Some(2)` for any other fuzzy match, and
/// `None` if it does not match. Lower is better.
pub fn rank(query: &str, text: &str) -> Option<u8> {
    if !matches(query, text) {
        return None;
    }
    let query = query.trim().to_lowercase();
    let text = text.to_lowercase();
    Some(if text.starts_with(&query) {
        0
    } else if text.contains(&query) {
        1
    } else {
        2
    })
}

/// Whether every character of `query` appears in `text`, in order.
pub fn matches(query: &str, text: &str) -> bool {
    let mut text = text.chars().flat_map(char::to_lowercase);
    query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .all(|wanted| text.any(|c| c == wanted))
}

#[cfg(test)]
mod tests {
    use super::{matches, rank};

    #[test]
    fn closer_matches_rank_first() {
        assert_eq!(rank("chr", "chrome"), Some(0));
        assert_eq!(rank("chr", "Google Chrome"), Some(1));
        assert_eq!(rank("chr", "searchpartyuseragent"), Some(2));
        assert_eq!(rank("chr", "zsh"), None);
        assert_eq!(rank("", "zsh"), Some(0));
    }

    #[test]
    fn characters_in_order_ignoring_case_and_spaces() {
        assert!(matches("", "zsh"));
        assert!(matches("gch", "Google Chrome Helper"));
        assert!(matches("CHROME", "Google Chrome"));
        assert!(matches("go ch", "Google Chrome"));
        assert!(matches("zsh", "zsh"));
        assert!(!matches("hcg", "Google Chrome Helper"));
        assert!(!matches("zshh", "zsh"));
        assert!(!matches("x", "Google Chrome"));
    }
}

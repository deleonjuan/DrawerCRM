/// Splits text into `(piece, is_link)` runs; a link is an `http(s)://` word, minus trailing punctuation.
pub fn linkify(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let start = ["http://", "https://"].iter().filter_map(|p| rest.find(p)).min();
        let Some(i) = start else { break };
        let tail = &rest[i..];
        let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(|c: char| ".,;:!?)]}'\"".contains(c));
        plain.push_str(&rest[..i]);
        if url.len() <= url.find("//").map_or(0, |p| p + 2) {
            plain.push_str(&tail[..end.max(1)]); // a bare "http://": not a link
            rest = &tail[end.max(1)..];
            continue;
        }
        if !plain.is_empty() {
            out.push((std::mem::take(&mut plain), false));
        }
        out.push((url.to_string(), true));
        rest = &tail[url.len()..];
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push((plain, false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::linkify;

    #[test]
    fn finds_links_and_leaves_punctuation() {
        let l = linkify("see https://a.com/x?y=1, then (http://b.io). ok");
        let links: Vec<_> = l.iter().filter(|p| p.1).map(|p| p.0.as_str()).collect();
        assert_eq!(links, ["https://a.com/x?y=1", "http://b.io"]);
        assert_eq!(l.iter().map(|p| p.0.as_str()).collect::<String>(), "see https://a.com/x?y=1, then (http://b.io). ok");
        assert_eq!(linkify("no links, http:// alone"), [("no links, http:// alone".to_string(), false)]);
        assert!(linkify("").is_empty());
    }
}

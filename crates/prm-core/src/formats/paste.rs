//! Pasted bibliographies and identifiers. Parsing arbitrary reference lists is heuristic: every
//! candidate keeps its original text, carries a confidence, and goes to review. Lines that
//! contain only identifiers become identifier lookups instead.

use super::{person, ParseOutput, Parsed};
use crate::model::{Creator, Name, PartialDate, Reference};

pub fn identifiers(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let doi = re!(r"(?i)\b(10\.\d{4,9}/[^\s\]\)>,;]+)");
    let arxiv = re!(r"(?i)\barxiv:\s*(\d{4}\.\d{4,5}(v\d+)?)");
    let pmid = re!(r"(?i)\bPMID:?\s*(\d{5,9})");
    let pmc = re!(r"(?i)\b(PMC\d{5,9})\b");
    let isbn = re!(r"(?i)\bISBN(?:-1[03])?:?\s*([0-9X][0-9X\- ]{8,16}[0-9X])");
    for c in doi.captures_iter(text) {
        out.push(("doi".into(), c[1].trim_end_matches('.').to_string()));
    }
    for c in arxiv.captures_iter(text) {
        out.push(("arxiv".into(), c[1].to_string()));
    }
    for c in pmid.captures_iter(text) {
        out.push(("pmid".into(), c[1].to_string()));
    }
    for c in pmc.captures_iter(text) {
        out.push(("pmcid".into(), c[1].to_uppercase()));
    }
    for c in isbn.captures_iter(text) {
        out.push(("isbn".into(), c[1].replace([' ', '-'], "")));
    }
    out
}

/// Split pasted text into entries: blank-line separated, or one per line when each line looks
/// like a complete reference.
fn entries(text: &str) -> Vec<String> {
    let blocks: Vec<String> = text.split("\n\n").map(|b| b.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|b| !b.is_empty()).collect();
    if blocks.len() > 1 {
        return blocks;
    }
    text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// Initials as they stand after a family name: "J. P.", "J.-P.", "JP", "Th.".
fn is_initials(s: &str) -> bool {
    !crate::model::is_suffix(s) && re!(r"^(?:\p{Lu}\p{Ll}{0,2}\.[\s-]*)+$|^\p{Lu}{1,3}$|^\p{Lu}(?:[\s.-]+\p{Lu})+\.?$").is_match(s)
}

/// The authors of one reference-list entry ("Simmons, J. P., Nelson, L. D., & Simonsohn, U."),
/// with a note for every name that had to be guessed.
fn author_list(authors: &str) -> (Vec<Creator>, Vec<String>) {
    let mut out: Vec<Creator> = Vec::new();
    let mut notes = Vec::new();
    let mut text = authors.trim().to_string();
    let mut role = "author";
    if let Some(m) = re!(r"(?i)\s*\(eds?\.?\)\.?$").find(&text) {
        role = "editor";
        text.truncate(m.start());
    }
    if let Some(m) = re!(r"(?i),?\s*et al\.?$").find(&text) {
        text.truncate(m.start());
        notes.push("The list ends with “et al.”: add the other authors.".to_string());
    }
    // An ampersand or "and" before the last name is a separator after a comma or an initial.
    let text = re!(r",\s*(?:&|and)\s+").replace_all(&text, ", ");
    let text = re!(r"(\p{Lu}\.)\s+(?:&|and)\s+").replace_all(&text, "$1, ");
    // Between two single words it joins two family names; inside a longer name it belongs to it.
    let text = re!(r"^([^\s,]+)\s+(?:&|and)\s+([^\s,]+)(,|$)").replace(&text, "$1, $2$3");
    let text = re!(r",?\s*(?:\.\s?\.\s?\.|…)\s*").replace_all(&text, ", ");
    let parts: Vec<&str> = text.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    let mut guessed = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let fam = parts[i];
        let at = |n: usize| parts.get(i + n).copied().unwrap_or("");
        if is_initials(at(1)) {
            let suffix = crate::model::is_suffix(at(2));
            let name = if suffix { format!("{fam}, {}, {}", at(1), at(2)) } else { format!("{fam}, {}", at(1)) };
            out.push(person(role, &name));
            i += if suffix { 3 } else { 2 };
        } else if crate::model::is_suffix(at(1)) && is_initials(at(2)) {
            out.push(person(role, &format!("{fam}, {}, {}", at(1), at(2))));
            i += 3;
        } else {
            let bare = fam.trim_end_matches('.');
            let one_word = !bare.contains(' ');
            let acronym = one_word && bare.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
            if one_word && !acronym {
                // A family name on its own: the initials are missing.
                out.push(Creator { role: role.into(), name: Name::person(bare, "") });
                guessed.push(bare.to_string());
            } else {
                if !acronym && !super::looks_like_group(bare) {
                    guessed.push(bare.to_string());
                }
                out.push(Creator { role: role.into(), name: Name::org(bare) });
            }
            i += 1;
        }
    }
    if !guessed.is_empty() {
        notes.push(format!("Check the authors: {} has no initials in the list.", guessed.join(", ")));
    }
    (out, notes)
}

pub fn parse(text: &str) -> ParseOutput {
    let mut out = ParseOutput::default();
    // Author-date pattern: "Authors (Year). Title. Source, vol(issue), pages. doi"
    let ad = re!(r"^(?P<authors>.+?)\s*\((?P<year>\d{4}[a-z]?|n\.d\.|in press)(?:,[^)]*)?\)\.\s*(?P<title>[^.?!]+[.?!])\s*(?P<rest>.*)$");
    let src = re!(r"^(?P<journal>[^,]+),\s*(?P<vol>\d+)(?:\((?P<iss>[^)]+)\))?(?:,\s*(?P<pages>[\dA-Za-z]+(?:[-–][\dA-Za-z]+)?))?");
    for e in entries(text) {
        let ids = identifiers(&e);
        let mut r = Reference::default();
        r.origin = "import".into();
        let mut issues = Vec::new();
        let mut confidence = 0.3;
        let mut unsure = false;
        if let Some(c) = ad.captures(&e) {
            confidence = 0.6;
            let authors = c.name("authors").map(|m| m.as_str()).unwrap_or("");
            let (creators, mut notes) = author_list(authors);
            r.creators = creators;
            unsure = !notes.is_empty();
            issues.append(&mut notes);
            let y = c.name("year").map(|m| m.as_str()).unwrap_or("");
            r.issued = PartialDate::parse(y.trim_end_matches(|c: char| c.is_ascii_lowercase() && y.len() == 5));
            r.fields.insert("title".into(), c.name("title").map(|m| m.as_str().trim_end_matches('.').to_string()).unwrap_or_default());
            let rest = c.name("rest").map(|m| m.as_str()).unwrap_or("");
            if let Some(s) = src.captures(rest) {
                confidence = 0.75;
                r.rtype = "article-journal".into();
                r.fields.insert("container_title".into(), s["journal"].trim().to_string());
                r.fields.insert("volume".into(), s["vol"].to_string());
                if let Some(iss) = s.name("iss") {
                    r.fields.insert("issue".into(), iss.as_str().to_string());
                }
                if let Some(p) = s.name("pages") {
                    r.fields.insert("page".into(), p.as_str().to_string());
                }
            } else {
                r.rtype = "book".into();
                let publisher = rest.split(". ").next().unwrap_or("").trim().trim_end_matches('.');
                if !publisher.is_empty() && !publisher.starts_with("http") {
                    r.fields.insert("publisher".into(), publisher.to_string());
                }
                issues.push("Type guessed as book; check it.".into());
            }
        } else {
            r.rtype = "document".into();
            r.fields.insert("title".into(), e.chars().take(300).collect());
            issues.push("This text could not be read as a reference. Review it, or look it up by identifier.".into());
        }
        for (k, v) in &ids {
            r.fields.entry(k.clone()).or_insert_with(|| v.clone());
            confidence = f32::max(confidence, 0.7);
        }
        if unsure {
            confidence = f32::min(confidence, 0.6);
        }
        if confidence < 0.7 {
            issues.push(format!("Low confidence ({:.0}%): review every field.", confidence * 100.0));
        }
        out.records.push(Parsed { raw: e, record: r, issues, confidence });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(s: &str) -> Vec<String> {
        author_list(s).0.iter().map(|c| [c.name.surname(), c.name.given.clone(), c.name.suffix.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("|")).collect()
    }

    #[test]
    fn authors_of_a_reference_list_entry() {
        assert_eq!(names("Karasek, R. A., Jr."), ["Karasek|R. A.|Jr."]);
        assert_eq!(names("Karasek, R. A., Jr., & Theorell, T."), ["Karasek|R. A.|Jr.", "Theorell|T."]);
        assert_eq!(names("Simmons, J. P., Nelson, L. D., & Simonsohn, U."), ["Simmons|J. P.", "Nelson|L. D.", "Simonsohn|U."]);
        assert_eq!(names("Chen, L. & Patel, M."), ["Chen|L.", "Patel|M."]);
        assert_eq!(names("Sartre, J.-P., . . . de Beauvoir, S."), ["Sartre|J.-P.", "de Beauvoir|S."]);
        assert_eq!(names("Centers for Disease Control and Prevention"), ["Centers for Disease Control and Prevention"]);
        assert!(author_list("Simmons, J. P., & Simonsohn, U.").1.is_empty());
        assert!(author_list("American Psychological Association").1.is_empty());
    }

    #[test]
    fn a_name_without_initials_is_kept_and_asks_for_review() {
        let (c, notes) = author_list("Family, A. B., & Other");
        assert_eq!(c.len(), 2);
        assert_eq!(c[1].name.surname(), "Other");
        assert_eq!(c[1].name.kind, crate::model::NameKind::Person);
        assert!(notes[0].contains("Other"));
        let p = parse("Family, A. B., & Other (2020). A title. Journal, 3(2), 1-9.");
        assert!(p.records[0].confidence < 0.7);
    }

    #[test]
    fn editors_are_editors() {
        let (c, _) = author_list("Denzin, N. K., & Lincoln, Y. S. (Eds.).");
        assert!(c.len() == 2 && c.iter().all(|x| x.role == "editor"));
    }
}

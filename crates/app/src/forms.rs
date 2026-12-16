//! Reading a submitted HTML form (feature 001 T041 to T044).
//!
//! `application/x-www-form-urlencoded` bodies, parsed into pairs so that a field that occurs more
//! than once (a group of checkboxes) keeps every value. Nothing here validates: handlers check the
//! values they use and answer with field messages from the translation layer.

/// The pairs of a submitted form.
#[derive(Clone, Debug, Default)]
pub struct Form(Vec<(String, String)>);

impl Form {
    pub(crate) fn from_fields(fields: Vec<(String, String)>) -> Self {
        Self(fields)
    }

    pub fn parse(body: &[u8]) -> Form {
        Form(
            form_urlencoded::parse(body)
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect(),
        )
    }

    /// The fields whose names start with `prefix`, renamed without it. A page with several forms of
    /// one kind gives each form's fields a prefix of their own (`year-new_label`), so the ids on the
    /// page stay unique; the handler reads its form back under the plain names.
    pub fn scoped(&self, prefix: &str) -> Form {
        Form(
            self.0
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix(prefix)
                        .map(|name| (name.to_string(), v.clone()))
                })
                .collect(),
        )
    }

    /// The first value of `name`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The first value of `name`, trimmed; empty when absent.
    pub fn text(&self, name: &str) -> String {
        self.get(name)
            .map(str::trim)
            .unwrap_or_default()
            .to_string()
    }

    /// The first value of `name`, trimmed, or `None` when absent or blank.
    pub fn optional(&self, name: &str) -> Option<String> {
        Some(self.text(name)).filter(|v| !v.is_empty())
    }

    /// Every pair, in order.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Every value of `name`, in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }
}

/// Query-string text for a value (`?email=…`).
pub fn url_encode(value: &str) -> String {
    form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_fields_keep_every_value_and_text_is_decoded() {
        let form = Form::parse(
            "name=%D9%87%D8%A7%D9%84%D8%A9&grants=tuition&grants=contact_visibility&blank=+++"
                .as_bytes(),
        );
        assert_eq!(form.text("name"), "هالة");
        assert_eq!(form.all("grants"), ["tuition", "contact_visibility"]);
        assert_eq!(form.optional("blank"), None);
        assert_eq!(form.optional("missing"), None);
        assert_eq!(form.get("missing"), None);
    }

    #[test]
    fn a_scoped_form_keeps_only_its_own_fields_under_their_plain_names() {
        let form = Form::parse(
            b"year-new_label=2026&year-new_starts_on=2026-09-01&year-7_label=other&label=bare",
        );
        let new = form.scoped("year-new_");
        assert_eq!(new.get("label"), Some("2026"));
        assert_eq!(new.get("starts_on"), Some("2026-09-01"));
        assert_eq!(new.get("year-7_label"), None);
        assert_eq!(form.scoped("year-7_").text("label"), "other");
        assert_eq!(form.scoped("nothing_").get("label"), None);
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(url_encode("a+b@example.test"), "a%2Bb%40example.test");
    }
}

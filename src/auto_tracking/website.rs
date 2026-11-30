use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::{borrow::Cow, collections::HashSet};
use url::Url;

pub(super) struct WebsitePrefix {
    url: Url,
    explicit_scheme: bool,
}

impl WebsitePrefix {
    pub(super) fn parse(input: &str) -> Result<Self> {
        let input = input.trim();
        if input.is_empty()
            || input.starts_with('/')
            || input.chars().any(|c| c.is_whitespace() || c.is_control())
            || input.contains('\\')
        {
            bail!("Enter an HTTP or HTTPS website prefix, such as example.com/projects/");
        }
        let explicit_scheme = input
            .find("://")
            .is_some_and(|index| !input[..index].contains(['/', '?', '#']));
        let full = if explicit_scheme {
            Cow::Borrowed(input)
        } else {
            let lowered = input.to_ascii_lowercase();
            if lowered.starts_with("http:") || lowered.starts_with("https:") {
                bail!("Use http:// or https:// in a website prefix");
            }
            Cow::Owned(format!("https://{input}"))
        };
        let url = Url::parse(&full).context("Enter a valid website prefix")?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.has_host()
            || url.host_str().is_some_and(|host| host.contains('*'))
            || !url.username().is_empty()
            || url.password().is_some()
        {
            bail!("Enter an HTTP or HTTPS website prefix without credentials");
        }
        Ok(Self {
            url,
            explicit_scheme,
        })
    }

    fn as_str(&self) -> &str {
        if self.explicit_scheme {
            self.url.as_str()
        } else {
            &self.url[url::Position::BeforeHost..]
        }
    }

    #[cfg(any(windows, test))]
    pub(super) fn matches(&self, url: &Url) -> bool {
        (!self.explicit_scheme || self.url.scheme() == url.scheme())
            && self.url.host() == url.host()
            && self.url.port() == url.port()
            && url[url::Position::BeforePath..].starts_with(&self.url[url::Position::BeforePath..])
    }
}

pub(super) fn prefixes(value: &Value) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let mut prefixes = Vec::new();
    for value in value
        .as_array()
        .context("Enter a list of website prefixes")?
    {
        let input = value.as_str().context("Expected a website prefix")?;
        let prefix = WebsitePrefix::parse(input)?;
        if seen.insert(prefix.as_str().to_owned()) {
            prefixes.push(prefix.as_str().to_owned());
        }
    }
    Ok(prefixes)
}

#[cfg(any(windows, test))]
pub(super) enum WebsiteActivity {
    // Retain a stopped group's pause while another app has focus or the URL is unavailable.
    Unobserved,
    Tab(Option<Url>),
}

#[cfg(any(windows, test))]
impl WebsiteActivity {
    pub(super) fn document(value: &str) -> Self {
        if value.is_empty() {
            return Self::Tab(None);
        }
        match Url::parse(value) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => Self::Tab(Some(url)),
            Ok(_) => Self::Tab(None),
            Err(_) => Self::Unobserved,
        }
    }
}

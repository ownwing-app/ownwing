//! The little XML DAV needs: request bodies parsed into an owned tree with resolved namespaces,
//! and a multistatus writer. Public so Files' WebDAV can reuse it.

pub const DAV: &str = "DAV:";
pub const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
pub const CS: &str = "http://calendarserver.org/ns/";
pub const APPLE: &str = "http://apple.com/ns/ical/";

/// An element: its namespace, local name, children and text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct El {
    pub ns: String,
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<El>,
    pub text: String,
}

impl El {
    pub fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }
    /// The first child with this name.
    pub fn child(&self, ns: &str, name: &str) -> Option<&El> {
        self.children.iter().find(|c| c.is(ns, name))
    }
    pub fn children_named<'a>(&'a self, ns: &'a str, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.children.iter().filter(move |c| c.is(ns, name))
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    /// Its text and its descendants', trimmed.
    pub fn text_all(&self) -> String {
        let mut s = self.text.clone();
        for c in &self.children {
            s.push_str(&c.text_all());
        }
        s.trim().to_string()
    }
}

/// Parses a request body. An empty body is `None` (PROPFIND's allprop).
pub fn parse(body: &[u8]) -> Result<Option<El>, String> {
    let s = std::str::from_utf8(body).map_err(|_| "the body isn't UTF-8".to_string())?;
    if s.trim().is_empty() {
        return Ok(None);
    }
    let opts = roxmltree::ParsingOptions { allow_dtd: false, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(s, opts).map_err(|e| format!("bad XML: {e}"))?;
    Ok(Some(own(doc.root_element())))
}

fn own(n: roxmltree::Node) -> El {
    let mut el = El {
        ns: n.tag_name().namespace().unwrap_or("").to_string(),
        name: n.tag_name().name().to_string(),
        attrs: n.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect(),
        ..Default::default()
    };
    for c in n.children() {
        if c.is_element() {
            el.children.push(own(c));
        } else if c.is_text() {
            el.text.push_str(c.text().unwrap_or(""));
        }
    }
    el
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\r' => o.push_str("&#13;"),
            c => o.push(c),
        }
    }
    o
}

/// The prefix the multistatus root declares for a namespace, if any.
pub fn prefix(ns: &str) -> Option<&'static str> {
    Some(match ns {
        DAV => "d",
        CALDAV => "c",
        CARDDAV => "card",
        CS => "cs",
        APPLE => "a",
        _ => return None,
    })
}

/// A property name (namespace, local name).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Name(pub String, pub String);

impl Name {
    pub fn new(ns: &str, name: &str) -> Self {
        Name(ns.into(), name.into())
    }
    pub fn of(el: &El) -> Self {
        Name(el.ns.clone(), el.name.clone())
    }
    /// `<p:name>inner</p:name>`, or empty when `inner` is empty.
    pub fn element(&self, inner: &str) -> String {
        let (open, close) = match prefix(&self.0) {
            Some(p) => (format!("{p}:{}", self.1), format!("{p}:{}", self.1)),
            None => (format!("x:{} xmlns:x=\"{}\"", self.1, escape(&self.0)), format!("x:{}", self.1)),
        };
        if inner.is_empty() { format!("<{open}/>") } else { format!("<{open}>{inner}</{close}>") }
    }
}

/// One `<d:response>`: an href and its properties grouped by status.
#[derive(Default)]
pub struct Response {
    pub href: String,
    /// found properties: (name, inner XML)
    pub ok: Vec<(Name, String)>,
    /// (status code, names)
    pub other: Vec<(u16, Vec<Name>)>,
    /// a status for the whole response (sync-collection's deleted members)
    pub status: Option<u16>,
}

fn status_line(code: u16) -> String {
    let reason = http::StatusCode::from_u16(code).ok().and_then(|s| s.canonical_reason()).unwrap_or("");
    format!("HTTP/1.1 {code} {reason}")
}

/// A `207 Multi-Status` body; `sync_token` for sync-collection.
pub fn multistatus(responses: &[Response], sync_token: Option<&str>) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:cs=\"http://calendarserver.org/ns/\" xmlns:a=\"http://apple.com/ns/ical/\">",
    );
    for r in responses {
        o.push_str("<d:response><d:href>");
        o.push_str(&escape(&r.href));
        o.push_str("</d:href>");
        if let Some(s) = r.status {
            o.push_str(&format!("<d:status>{}</d:status>", status_line(s)));
        }
        if !r.ok.is_empty() {
            o.push_str("<d:propstat><d:prop>");
            for (n, v) in &r.ok {
                o.push_str(&n.element(v));
            }
            o.push_str(&format!("</d:prop><d:status>{}</d:status></d:propstat>", status_line(200)));
        }
        for (code, names) in &r.other {
            if names.is_empty() {
                continue;
            }
            o.push_str("<d:propstat><d:prop>");
            for n in names {
                o.push_str(&n.element(""));
            }
            o.push_str(&format!("</d:prop><d:status>{}</d:status></d:propstat>", status_line(*code)));
        }
        o.push_str("</d:response>");
    }
    if let Some(t) = sync_token {
        o.push_str(&format!("<d:sync-token>{}</d:sync-token>", escape(t)));
    }
    o.push_str("</d:multistatus>\n");
    o
}

/// A `<d:error>` body naming one precondition (RFC 4918 § 16).
pub fn error(ns: &str, name: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:error xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:card=\"urn:ietf:params:xml:ns:carddav\">{}</d:error>\n", Name::new(ns, name).element(""))
}

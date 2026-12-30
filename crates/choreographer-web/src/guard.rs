//! Decides whether a request comes from the user. See "The web page" in `docs/architecture.md`.

/// The addresses under which the page can be opened, and who may do so through Tailscale.
#[derive(Debug, Clone)]
pub struct Guard {
    local: [String; 2],
    tailscale: Option<Tailscale>,
}

#[derive(Debug, Clone)]
pub struct Tailscale {
    /// As the browser sends it, so with a port if that is not 443.
    pub host: String,
    pub user: String,
}

/// The parts of a request that say where it comes from.
pub struct Origin<'a> {
    pub headers: &'a [(String, String)],
    /// Whether the request asks for data or changes something. Everything else is only the empty
    /// page, which a link on another website may open.
    pub is_for_data: bool,
}

impl Guard {
    pub fn new(port: u16, tailscale: Option<Tailscale>) -> Self {
        Self {
            local: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
            tailscale,
        }
    }

    /// Whether the address, the website and the Tailscale user are right. The secret of the
    /// device is checked after this.
    pub fn admits(&self, request: &Origin<'_>) -> bool {
        let Some(host) = request.only("host").map(str::to_ascii_lowercase) else {
            return false;
        };
        let expected = if self.local.contains(&host) {
            // Tailscale passes on the `Host` that a client chose, so this can come from anybody in
            // the tailnet. Nothing between a browser on this computer and us adds such headers.
            if request.came_through_a_proxy() {
                return false;
            }
            format!("http://{host}")
        } else {
            let Some(tailscale) = &self.tailscale else {
                return false;
            };
            // Tailscale removes this header from requests and adds its own. There is none for
            // devices with a tag and for Funnel, which is open to everybody.
            let user = request.only("tailscale-user-login");
            let is_user = user.is_some_and(|user| user.eq_ignore_ascii_case(&tailscale.user));
            if !host.eq_ignore_ascii_case(&tailscale.host) || !is_user {
                return false;
            }
            if request.has("tailscale-funnel-request") {
                return false;
            }
            format!("https://{host}")
        };
        match request.only("origin") {
            Some(origin) => origin.eq_ignore_ascii_case(&expected),
            // Browsers send it with every POST, and all requests for data are that.
            None => !request.is_for_data && !request.has("origin"),
        }
    }
}

impl<'a> Origin<'a> {
    fn values<'b>(&self, name: &'b str) -> impl Iterator<Item = &'a str> + use<'a, 'b> {
        let named = self.headers.iter();
        let named = named.filter(move |(other, _)| other.eq_ignore_ascii_case(name));
        named.map(|(_, value)| value.as_str())
    }

    fn has(&self, name: &str) -> bool {
        self.values(name).next().is_some()
    }

    /// The value of a header that is there exactly once.
    pub fn only(&self, name: &str) -> Option<&'a str> {
        let mut values = self.values(name);
        values.next().filter(|_| values.next().is_none())
    }

    fn came_through_a_proxy(&self) -> bool {
        self.headers.iter().any(|(name, _)| {
            let name = name.to_ascii_lowercase();
            let prefixes = ["tailscale-", "x-forwarded-", "forwarded", "via"];
            prefixes.iter().any(|prefix| name.starts_with(prefix))
        })
    }
}

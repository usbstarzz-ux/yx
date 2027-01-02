use crate::json::Json;
use crate::mac::site::Service;

const MOST_PAGES: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Private,
    Friends,
    Public,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Signal {
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub id: String,
    pub code: String,
    pub name: String,
    pub owner: String,
    pub people: Vec<String>,
    pub playing: u32,
    pub room: u32,
    pub ping: f64,
    pub signal: Option<Signal>,
}

impl Server {
    fn read(json: &Json) -> Server {
        let name_of = |person: &Json| {
            let shown = person.get("displayName").text();
            let name = if shown.is_empty() {
                person.get("name").text()
            } else {
                shown
            };
            name.to_string()
        };
        Server {
            id: json.get("id").text().into(),
            code: json.get("accessCode").text().into(),
            name: json.get("name").text().into(),
            owner: name_of(json.get("owner")),
            people: json
                .get("players")
                .list()
                .iter()
                .map(name_of)
                .filter(|name| !name.is_empty())
                .collect(),
            playing: json.get("playing").number() as u32,
            room: json.get("maxPlayers").number() as u32,
            ping: json.get("ping").number(),
            signal: match json.get("pingSignalLevel").text() {
                "Low" => Some(Signal::Low),
                "Medium" => Some(Signal::Medium),
                "High" => Some(Signal::High),
                _ => None,
            },
        }
    }

    pub fn link(&self, place: u64) -> String {
        if self.code.is_empty() {
            format!("roblox://placeId={place}&gameInstanceId={}", self.id)
        } else {
            format!("roblox://placeId={place}&accessCode={}", self.code)
        }
    }
}

pub fn best_first(mut servers: Vec<Server>) -> Vec<Server> {
    servers.sort_by(|a, b| {
        b.signal
            .partial_cmp(&a.signal)
            .unwrap()
            .then(a.ping.total_cmp(&b.ping))
    });
    servers
}

pub fn servers(service: &Service, place: u64, kind: Kind) -> Result<Vec<Server>, String> {
    let (path, cursor) = match kind {
        Kind::Private => ("private-servers?", "exclusiveStartKeyCursor"),
        Kind::Friends => ("servers/Friend?limit=25", "cursor"),
        Kind::Public => (
            "servers/Public?sortOrder=Desc&excludeFullGames=true&limit=100",
            "cursor",
        ),
    };
    let path = format!("/v1/games/{place}/{path}");
    let mut answer = service.get("games", &path)?;
    let mut servers = vec![];
    for page in 1.. {
        servers.extend(answer.get("data").list().iter().map(Server::read));
        let next = answer.get("nextPageCursor").text();
        if next.is_empty() || kind == Kind::Public || page == MOST_PAGES {
            break;
        }
        let mark = next.replace('+', "%2B").replace('=', "%3D");
        match service.get("games", &format!("{path}&{cursor}={mark}")) {
            Ok(more) => answer = more,
            Err(_) => break,
        }
    }
    Ok(servers)
}

pub fn make_private_server(service: &Service, universe: u64, name: &str) -> Result<(), String> {
    let path = format!("/v1/games/vip-servers/{universe}");
    let body = format!(
        "{{\"name\":{},\"newJoinCode\":true}}",
        quoted(name)
    );
    let answer = service.post("games", &path, &body);
    match answer {
        Ok(_) => Ok(()),
        Err(reason) => {
            let body = format!(
                "{{\"name\":{},\"expectedPrice\":0,\"newJoinCode\":true}}",
                quoted(name)
            );
            service
                .post("games", &path, &body)
                .map(|_| ())
                .map_err(|_| reason)
        }
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            letter if letter < ' ' => out.push_str(&format!("\\u{:04x}", letter as u32)),
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_and_their_links() {
        let list = Json::read(
            r#"[{"id":null,"maxPlayers":12,"playing":0,"players":[],"name":"Mine",
                 "accessCode":"11-22","owner":{"name":"me","displayName":"Me"}},
                {"id":"aa-bb","maxPlayers":8,"playing":8,"ping":45,"pingSignalLevel":"High",
                 "players":[{"name":"friend","displayName":""},{}]}]"#,
        )
        .unwrap();
        let [private, public] = [0, 1].map(|i| Server::read(&list.list()[i]));
        assert_eq!(
            (private.name.as_str(), private.owner.as_str()),
            ("Mine", "Me")
        );
        assert_eq!(private.link(7), "roblox://placeId=7&accessCode=11-22");
        assert_eq!(public.link(7), "roblox://placeId=7&gameInstanceId=aa-bb");
        assert_eq!(public.people, ["friend"]);
        assert_eq!((public.ping, public.signal), (45.0, Some(Signal::High)));
    }

    #[test]
    fn good_connections_come_first() {
        use Signal::*;
        let list = [
            ("far", 40.0, Some(Low)),
            ("slow", 90.0, Some(High)),
            ("unknown", 10.0, None),
            ("fast", 30.0, Some(High)),
        ];
        let list = best_first(
            list.map(|(name, ping, signal)| Server {
                name: name.into(),
                ping,
                signal,
                ..Server::default()
            })
            .to_vec(),
        );
        let names: Vec<_> = list.iter().map(|server| server.name.as_str()).collect();
        assert_eq!(names, ["fast", "slow", "far", "unknown"]);
    }
}

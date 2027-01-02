use super::game::{game, place_of};
use super::*;
use crate::mac::net::games::{self, Kind, Server, Signal};
use crate::words::say;

pub fn private(page: &Where, service: &Service, _: &str) -> Answer {
    let game = game(page, service)?;
    let place = place_of(&game);
    let universe = game.get("id").number() as u64;
    let title = Block::Title(say!("Private servers"), None);
    let make = Block::Choices(vec![(
        say!("Make a private server"),
        Action::MakePrivateServer(universe),
        false,
    )]);
    let servers = match games::servers(service, place, Kind::Private) {
        Ok(servers) => servers,
        Err(reason) => return Ok(vec![title, make, Block::Note(reason)].into()),
    };
    if servers.is_empty() {
        let note = say!("You have none in this game yet.");
        return Ok(vec![title, make, Block::Note(note)].into());
    }
    let mut found = with_rows(title, &servers, Kind::Private, place);
    found.blocks.insert(1, make);
    Ok(found)
}

pub fn friends(page: &Where, service: &Service, _: &str) -> Answer {
    let place = place_of(&game(page, service)?);
    let servers = games::servers(service, place, Kind::Friends).unwrap_or_default();
    if servers.is_empty() {
        return Ok(Found::default());
    }
    let title = Block::Title(say!("Servers with your friends"), None);
    let servers = games::best_first(servers);
    Ok(with_rows(title, &servers, Kind::Friends, place))
}

pub fn public(page: &Where, service: &Service, _: &str) -> Answer {
    let place = place_of(&game(page, service)?);
    let title = Block::Title(say!("Public servers"), None);
    let servers = match games::servers(service, place, Kind::Public) {
        Ok(servers) => games::best_first(servers),
        Err(reason) => return Ok(vec![title, Block::Note(reason)].into()),
    };
    if servers.is_empty() {
        let note = say!("Nobody plays this at the moment.");
        return Ok(vec![title, Block::Note(note)].into());
    }
    Ok(with_rows(title, &servers, Kind::Public, place))
}

fn with_rows(title: Block, servers: &[Server], kind: Kind, place: u64) -> Found {
    let mut blocks = vec![title];
    for server in servers {
        let (title, about) = describe(server, kind);
        blocks.push(Block::Row(Row {
            title,
            about,
            buttons: vec![Button::strong(
                say!("Join"),
                Action::Join(server.link(place)),
            )],
            ..Row::default()
        }));
    }
    blocks.into()
}

fn describe(server: &Server, kind: Kind) -> (String, String) {
    let players = match (server.playing, server.room) {
        (0, _) => say!("empty"),
        (playing, room) => say!("{} of {} players", playing, room),
    };
    let distance = match server.signal {
        Some(Signal::High) => say!("good connection"),
        Some(Signal::Medium) => say!("fair connection"),
        Some(Signal::Low) => say!("weak connection"),
        None if server.ping > 0.0 => say!("{} ms average ping", server.ping.round()),
        None => String::new(),
    };
    let join = |parts: &[&str]| {
        let parts: Vec<_> = parts.iter().filter(|part| !part.is_empty()).collect();
        let parts: Vec<&str> = parts.into_iter().copied().collect();
        parts.join("  ·  ")
    };
    let people = server.people.join(", ");
    match kind {
        Kind::Private => {
            let owner = if server.owner.is_empty() {
                String::new()
            } else {
                say!("by {}", server.owner)
            };
            (server.name.clone(), join(&[&owner, &players, &people]))
        }
        Kind::Friends if !people.is_empty() => (people, join(&[&players, &distance])),
        _ => (players, distance),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, ping: f64, signal: Option<Signal>) -> Server {
        Server {
            name: name.into(),
            playing: 3,
            room: 12,
            ping,
            signal,
            ..Server::default()
        }
    }

    #[test]
    fn rows_say_who_and_how_far() {
        let mut private = server("Mine", 0.0, None);
        private.owner = "Me".into();
        let (title, about) = describe(&private, Kind::Private);
        assert_eq!(
            (title.as_str(), about.as_str()),
            ("Mine", "by Me  ·  3 of 12 players")
        );
        let near = server("", 31.0, Some(Signal::High));
        assert_eq!(describe(&near, Kind::Public).1, "good connection");
        assert_eq!(
            describe(&server("", 31.0, None), Kind::Public).1,
            "31 ms average ping"
        );
    }
}

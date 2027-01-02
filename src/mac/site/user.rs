use super::address::{Circle, Things};
use super::block::Deed;
use super::picture::Kind;
use super::service::{day, short};
use super::things::{badge_tiles, game_tiles};
use super::*;
use crate::json::Json;
use crate::words::say;

const PREVIEW: usize = 6;

pub fn id_of(page: &Where, service: &Service) -> Result<u64, String> {
    match page {
        Where::Profile(id)
        | Where::People(id, _)
        | Where::Inventory(id, _)
        | Where::Favorites(id)
        | Where::Groups(id) => service.user(*id),
        _ => Err(String::new()),
    }
}

pub fn shown_name(user: &Json) -> String {
    let shown = user.get("displayName").text();
    let name = if shown.is_empty() {
        user.get("name").text()
    } else {
        shown
    };
    name.to_string()
}

pub fn tabs(id: u64, now: &Where) -> Block {
    let choice = |label: String, page: Where| {
        let is_here = std::mem::discriminant(&page) == std::mem::discriminant(now);
        (label, Action::Go(page), is_here)
    };
    Block::Choices(vec![
        choice(say!("Profile"), Where::Profile(id)),
        choice(say!("Friends"), Where::People(id, Circle::Friends)),
        choice(say!("Inventory"), Where::Inventory(id, Things::All)),
        choice(say!("Favorites"), Where::Favorites(id)),
    ])
}

pub fn small_head(id: u64, now: &Where, service: &Service) -> Result<Vec<Block>, String> {
    let user = service.get_once("users", &format!("/v1/users/{id}"))?;
    let row = Row {
        picture: Some((Kind::Head, id)),
        round: true,
        title: shown_name(&user),
        about: format!("@{}", user.get("name").text()),
        open: Some(Action::Go(Where::Profile(id))),
        buttons: vec![],
    };
    Ok(vec![Block::Row(row), tabs(id, now)])
}

pub fn title_with_more(title: String, page: Where) -> Block {
    let button = Button::quiet(say!("See all"), Action::Go(page));
    Block::Title(title, Some(button))
}

pub struct Presence {
    pub about: String,
    pub rank: u32,
    pub join: Option<Action>,
}

impl Presence {
    pub fn read(json: &Json) -> Presence {
        let place = json.get("placeId").number() as u64;
        let server = json.get("gameId").text();
        let last = json.get("lastLocation").text();
        let (rank, about) = match json.get("userPresenceType").number() as u32 {
            2 if !last.is_empty() => (0, say!("Plays {}", last)),
            2 => (0, say!("In a game")),
            3 => (1, say!("In Studio")),
            1 => (1, say!("Online")),
            _ => (2, String::new()),
        };
        let can_join = rank == 0 && place != 0 && !server.is_empty();
        let link = || format!("roblox://placeId={place}&gameInstanceId={server}");
        Presence {
            about,
            rank,
            join: can_join.then(|| Action::Join(link())),
        }
    }
}

pub fn presences(service: &Service, ids: &[u64]) -> Vec<(u64, Presence)> {
    let mut all = vec![];
    for some in ids.chunks(50) {
        let body = format!("{{\"userIds\":[{}]}}", service::list_of(some));
        let Ok(answer) = service.post("presence", "/v1/presence/users", &body) else {
            continue;
        };
        for json in answer.get("userPresences").list() {
            all.push((json.get("userId").number() as u64, Presence::read(json)));
        }
    }
    all
}

fn friend_button(service: &Service, me: u64, id: u64) -> Option<Button> {
    let path = format!("/v1/users/{me}/friends/statuses?userIds={id}");
    let answer = service.get("friends", &path).ok()?;
    let status = answer.get("data").list().first()?.get("status").clone();
    Some(match status.text() {
        "Friends" => Button::quiet(say!("Remove friend"), Action::Do(Deed::Unfriend(id))),
        "RequestReceived" => Button::strong(say!("Accept"), Action::Do(Deed::Accept(id))),
        "NotFriends" => Button::strong(say!("Add friend"), Action::Do(Deed::Befriend(id))),
        _ => return None,
    })
}

fn follow_button(service: &Service, id: u64) -> Option<Button> {
    let body = format!("{{\"targetUserIds\":[{id}]}}");
    let answer = service
        .post("friends", "/v1/user/following-exists", &body)
        .ok()?;
    let first = answer.get("followings").list().first()?.clone();
    Some(if *first.get("isFollowing") == Json::Flag(true) {
        Button::quiet(say!("Unfollow"), Action::Do(Deed::Unfollow(id)))
    } else {
        Button::quiet(say!("Follow"), Action::Do(Deed::Follow(id)))
    })
}

pub fn head(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let user = service.get_once("users", &format!("/v1/users/{id}"))?;
    let circles = [
        ("friends", say!("friends"), Circle::Friends),
        ("followers", say!("followers"), Circle::Followers),
        ("followings", say!("following"), Circle::Following),
    ];
    let mut numbers = vec![];
    let mut buttons = vec![];
    let mut about = String::new();
    std::thread::scope(|scope| {
        let count = |name: &'static str| {
            scope.spawn(move || {
                let path = format!("/v1/users/{id}/{name}/count");
                service.get("friends", &path).ok()
            })
        };
        let counts = circles.map(|(name, label, circle)| (count(name), label, circle));
        let presence = scope.spawn(|| presences(service, &[id]).into_iter().next());
        let mut own = vec![];
        if let Some(me) = service.me().ok().filter(|me| *me != 0 && *me != id) {
            own.push(scope.spawn(move || friend_button(service, me, id)));
            own.push(scope.spawn(move || follow_button(service, id)));
        }
        for (count, label, circle) in counts {
            if let Some(answer) = count.join().ok().flatten() {
                let number = short(answer.get("count").number());
                let action = Action::Go(Where::People(id, circle));
                numbers.push((number, label, Some(action)));
            }
        }
        if let Some((_, presence)) = presence.join().ok().flatten() {
            about = presence.about;
            buttons.extend(
                presence
                    .join
                    .map(|join| Button::strong(say!("Join game"), join)),
            );
        }
        for button in own {
            buttons.extend(button.join().ok().flatten());
        }
    });
    let joined = day(user.get("created").text());
    let head = Head {
        picture: Some((Kind::Head, id)),
        shape: Shape::Round,
        title: shown_name(&user),
        under: say!("@{}  ·  since {}", user.get("name").text(), joined),
        about,
        numbers,
        buttons,
    };
    let mut blocks = vec![Block::Head(head), tabs(id, page)];
    if *user.get("isBanned") == Json::Flag(true) {
        blocks.push(Block::Note(say!("This account is banned.")));
    }
    let description = user.get("description").text().trim();
    if !description.is_empty() {
        blocks.push(Block::Text(description.into()));
    }
    Ok(blocks.into())
}

pub fn friends(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let all = people::friends_of(service, id)?;
    if all.is_empty() {
        return Ok(Found::default());
    }
    let title = say!("Friends ({})", all.len());
    let first: Vec<u64> = all.into_iter().take(PREVIEW).collect();
    let title = title_with_more(title, Where::People(id, Circle::Friends));
    let tiles = people::tiles(service, &first);
    Ok(vec![title, Block::Grid(Tiles::People, tiles)].into())
}

pub fn games(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let path = format!("/v2/users/{id}/games?accessFilter=Public&limit=12&sortOrder=Desc");
    let mut tiles = game_tiles(&service.get("games", &path)?);
    tiles.truncate(PREVIEW);
    Ok(section(say!("Games"), Tiles::Games, tiles))
}

pub fn section(title: String, kind: Tiles, tiles: Vec<Tile>) -> Found {
    if tiles.is_empty() {
        return Found::default();
    }
    vec![Block::Title(title, None), Block::Grid(kind, tiles)].into()
}

pub fn groups(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let mut tiles = group::tiles_of(service, id)?;
    tiles.truncate(PREVIEW);
    Ok(section(say!("Communities"), Tiles::Things, tiles))
}

pub fn favorites(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let path = format!("/v2/users/{id}/favorite/games?limit=10&sortOrder=Desc");
    let mut tiles = game_tiles(&service.get("games", &path)?);
    if tiles.is_empty() {
        return Ok(Found::default());
    }
    tiles.truncate(PREVIEW);
    let title = title_with_more(say!("Favorites"), Where::Favorites(id));
    Ok(vec![title, Block::Grid(Tiles::Games, tiles)].into())
}

pub fn badges(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let path = format!("/v1/users/{id}/badges?limit=10&sortOrder=Desc");
    let mut tiles = badge_tiles(&service.get("badges", &path)?);
    tiles.truncate(PREVIEW);
    Ok(section(say!("Badges"), Tiles::Things, tiles))
}

use std::collections::HashMap;

use super::address::{encoded, Circle, ME};
use super::block::{Deed, Field};
use super::picture::Kind;
use super::service::list_of;
use super::user::{id_of, presences, shown_name, small_head};
use super::*;
use crate::json::Json;
use crate::words::say;

const NAMES_AT_ONCE: usize = 100;

fn next_page(json: &Json) -> Option<String> {
    let next = json.get("nextPageCursor").text();
    (!next.is_empty()).then(|| next.to_string())
}

pub fn with_cursor(path: String, cursor: &str) -> String {
    if cursor.is_empty() {
        path
    } else {
        format!("{path}&cursor={}", encoded(cursor))
    }
}

pub fn found(json: &Json, blocks: Vec<Block>) -> Found {
    Found {
        blocks,
        next: next_page(json),
    }
}

fn ids(json: &Json) -> Vec<u64> {
    let people = json.get("data").list().iter();
    people
        .map(|person| person.get("id").number() as u64)
        .collect()
}

pub fn friends_of(service: &Service, id: u64) -> Result<Vec<u64>, String> {
    let path = format!("/v1/users/{id}/friends");
    Ok(ids(&service.get_once("friends", &path)?))
}

fn names(service: &Service, ids: &[u64]) -> HashMap<u64, (String, String)> {
    let mut names = HashMap::new();
    for some in ids.chunks(NAMES_AT_ONCE) {
        let body = format!(
            "{{\"userIds\":[{}],\"excludeBannedUsers\":false}}",
            list_of(some)
        );
        let Ok(answer) = service.post("users", "/v1/users", &body) else {
            break;
        };
        for user in answer.get("data").list() {
            let id = user.get("id").number() as u64;
            names.insert(id, (shown_name(user), user.get("name").text().to_string()));
        }
    }
    names
}

pub fn tiles(service: &Service, ids: &[u64]) -> Vec<Tile> {
    let (names, presences) = std::thread::scope(|scope| {
        let names = scope.spawn(|| names(service, ids));
        let presences = scope.spawn(|| presences(service, ids));
        (
            names.join().unwrap_or_default(),
            presences.join().unwrap_or_default(),
        )
    });
    let mut presences: HashMap<_, _> = presences.into_iter().collect();
    let mut people: Vec<(u32, Tile)> = vec![];
    for id in ids {
        let (shown, name) = names.get(id).cloned().unwrap_or_default();
        let presence = presences.remove(id);
        let rank = presence.as_ref().map_or(2, |presence| presence.rank);
        let about = presence.map_or(String::new(), |presence| presence.about);
        people.push((
            rank,
            Tile {
                picture: (Kind::Head, *id),
                title: shown,
                about: if about.is_empty() {
                    format!("@{name}")
                } else {
                    about
                },
                action: Action::Go(Where::Profile(*id)),
            },
        ));
    }
    people.sort_by_key(|(rank, _)| *rank);
    people.into_iter().map(|(_, tile)| tile).collect()
}

pub fn head(page: &Where, service: &Service, _: &str) -> Answer {
    let Where::People(who, now) = page else {
        return Ok(Found::default());
    };
    let id = id_of(page, service)?;
    let mut blocks = small_head(id, page, service)?;
    let mut circles = vec![
        (say!("Friends"), Circle::Friends),
        (say!("Followers"), Circle::Followers),
        (say!("Following"), Circle::Following),
    ];
    if *who == ME || service.is_me(id) {
        circles.push((say!("Requests"), Circle::Requests));
    }
    let choices = circles.into_iter().map(|(label, circle)| {
        let page = Where::People(id, circle);
        (label, Action::Go(page), circle == *now)
    });
    blocks.push(Block::Choices(choices.collect()));
    Ok(blocks.into())
}

pub fn list(page: &Where, service: &Service, cursor: &str) -> Answer {
    let Where::People(_, circle) = page else {
        return Ok(Found::default());
    };
    let id = id_of(page, service)?;
    if *circle == Circle::Requests {
        return requests(service, cursor);
    }
    let (json, all) = match circle {
        Circle::Friends => (Json::Null, friends_of(service, id)?),
        _ => {
            let word = match circle {
                Circle::Followers => "followers",
                _ => "followings",
            };
            let path = format!("/v1/users/{id}/{word}?limit=50&sortOrder=Desc");
            let json = service.get("friends", &with_cursor(path, cursor))?;
            let all = ids(&json);
            (json, all)
        }
    };
    if all.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("Nobody yet."))].into());
    }
    let tiles = tiles(service, &all);
    Ok(found(&json, vec![Block::Grid(Tiles::People, tiles)]))
}

fn requests(service: &Service, cursor: &str) -> Answer {
    let path = "/v1/my/friends/requests?limit=50&sortOrder=Desc".to_string();
    let json = service.get("friends", &with_cursor(path, cursor))?;
    let all = ids(&json);
    if all.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("No friend requests."))].into());
    }
    let names = names(service, &all);
    let row = |id: &u64| {
        let (shown, name) = names.get(id).cloned().unwrap_or_default();
        Block::Row(Row {
            picture: Some((Kind::Head, *id)),
            round: true,
            title: shown,
            about: format!("@{name}"),
            open: Some(Action::Go(Where::Profile(*id))),
            buttons: vec![
                Button::quiet(say!("Decline"), Action::Do(Deed::Decline(*id))),
                Button::strong(say!("Accept"), Action::Do(Deed::Accept(*id))),
            ],
        })
    };
    Ok(found(&json, all.iter().map(row).collect()))
}

pub fn search_head(page: &Where, _: &Service, _: &str) -> Answer {
    let Where::Search(word) = page else {
        return Ok(Found::default());
    };
    let title = Block::Title(say!("Find people"), None);
    Ok(vec![
        title,
        Block::Field(Field {
            slot: 0,
            label: String::new(),
            hint: say!("Type a name and press Enter"),
            text: word.clone(),
            secret: false,
        }),
    ]
    .into())
}

pub fn search(page: &Where, service: &Service, cursor: &str) -> Answer {
    let word = match page {
        Where::Search(word) if word.trim().chars().count() >= 3 => word.trim(),
        _ => {
            let note = say!("Names have at least three letters.");
            return Ok(vec![Block::Note(note)].into());
        }
    };
    let path = format!("/v1/users/search?keyword={}&limit=25", encoded(word));
    let json = service.get("users", &with_cursor(path, cursor))?;
    let row = |user: &Json| {
        let id = user.get("id").number() as u64;
        Block::Row(Row {
            picture: Some((Kind::Head, id)),
            round: true,
            title: shown_name(user),
            about: format!("@{}", user.get("name").text()),
            open: Some(Action::Go(Where::Profile(id))),
            buttons: vec![],
        })
    };
    let rows: Vec<Block> = json.get("data").list().iter().map(row).collect();
    if rows.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("Nobody has this name."))].into());
    }
    Ok(found(&json, rows))
}

use super::address::encoded;
use super::picture::Kind;
use super::service::short;
use super::*;
use crate::words::say;

const SHOWN: usize = 20;
const SORTS: [&str; 5] = [
    "top-playing-now",
    "top-trending",
    "up-and-coming",
    "fun-with-friends",
    "top-revisited",
];

fn sort_id(page: &Where) -> &'static str {
    match page {
        Where::Home(sort) => SORTS
            .iter()
            .find(|known| **known == sort.as_str())
            .copied()
            .unwrap_or(SORTS[0]),
        _ => SORTS[0],
    }
}

fn sort_label(id: &str) -> String {
    match id {
        "top-trending" => say!("Trending"),
        "up-and-coming" => say!("Up and coming"),
        "fun-with-friends" => say!("Fun with friends"),
        "top-revisited" => say!("Top revisited"),
        _ => say!("Top playing now"),
    }
}

pub fn choices(page: &Where, _: &Service, _: &str) -> Answer {
    let now = sort_id(page);
    let choices = SORTS
        .iter()
        .map(|id| {
            (
                sort_label(id),
                Action::Go(Where::Home((*id).into())),
                *id == now,
            )
        })
        .collect();
    Ok(vec![Block::Title(say!("Play"), None), Block::Choices(choices)].into())
}

pub fn games(page: &Where, service: &Service, _: &str) -> Answer {
    let sort = sort_id(page);
    let path = format!("/v1/get-sort-content?sessionId=yx&sortId={}", encoded(sort));
    let json = service.get("apis", &path)?;
    let mut tiles = vec![];
    for game in json.get("games").list() {
        let universe = game.get("universeId").number() as u64;
        let place = game.get("rootPlaceId").number() as u64;
        if universe == 0 || place == 0 {
            continue;
        }
        tiles.push(Tile {
            picture: (Kind::Game, universe),
            title: game.get("name").text().trim().into(),
            about: say!("{} playing", short(game.get("playerCount").number())),
            action: Action::Go(Where::Game(place)),
        });
        if tiles.len() >= SHOWN {
            break;
        }
    }
    if tiles.is_empty() {
        return Ok(vec![Block::Note(say!("No games to show right now."))].into());
    }
    Ok(vec![Block::Grid(Tiles::Games, tiles)].into())
}

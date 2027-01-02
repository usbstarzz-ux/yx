use super::address::encoded;
use super::block::Field;
use super::picture::Kind;
use super::service::short;
use super::user::shown_name;
use super::*;
use crate::json::Json;
use crate::words::say;

const GAMES: usize = 12;
const PEOPLE: usize = 10;
const ITEMS: usize = 10;

fn query(page: &Where) -> &str {
    match page {
        Where::Find(word) => word.trim(),
        _ => "",
    }
}

pub fn head(page: &Where, _: &Service, _: &str) -> Answer {
    let word = query(page);
    Ok(vec![
        Block::Title(say!("Search"), None),
        Block::Field(Field {
            slot: 0,
            label: String::new(),
            hint: say!("Search games, people and items"),
            text: word.to_string(),
            secret: false,
        }),
    ]
    .into())
}

pub fn games(page: &Where, service: &Service, _: &str) -> Answer {
    let word = query(page);
    if word.is_empty() {
        return Ok(Found::default());
    }
    let path = format!(
        "/search-api/omni-search?searchQuery={}&pageToken=&sessionId=yx",
        encoded(word)
    );
    let json = service.get("apis", &path)?;
    let mut tiles = vec![];
    'groups: for group in json.get("searchResults").list() {
        for item in group.get("contents").list() {
            let universe = item.get("universeId").number() as u64;
            let place = item.get("rootPlaceId").number() as u64;
            if universe == 0 || place == 0 {
                continue;
            }
            tiles.push(Tile {
                picture: (Kind::Game, universe),
                title: item.get("name").text().trim().into(),
                about: say!("{} playing", short(item.get("playerCount").number())),
                action: Action::Go(Where::Game(place)),
            });
            if tiles.len() >= GAMES {
                break 'groups;
            }
        }
    }
    if tiles.is_empty() {
        return Ok(Found::default());
    }
    Ok(vec![
        Block::Title(say!("Games"), None),
        Block::Grid(Tiles::Games, tiles),
    ]
    .into())
}

pub fn people(page: &Where, service: &Service, _: &str) -> Answer {
    let word = query(page);
    if word.is_empty() {
        return Ok(Found::default());
    }
    if word.chars().count() < 3 {
        return Ok(Found::default());
    }
    let path = format!(
        "/v1/users/search?keyword={}&limit={}",
        encoded(word),
        PEOPLE
    );
    let json = service.get("users", &path)?;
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
    if rows.is_empty() {
        return Ok(Found::default());
    }
    let mut blocks = vec![Block::Title(say!("People"), None)];
    blocks.extend(rows);
    Ok(blocks.into())
}

pub fn items(page: &Where, service: &Service, _: &str) -> Answer {
    let word = query(page);
    if word.is_empty() {
        return Ok(Found::default());
    }
    let path = format!(
        "/v1/search/items/details?Category=All&Limit={}&SortType=0&Keyword={}",
        ITEMS,
        encoded(word)
    );
    let json = service.get("catalog", &path)?;
    let tiles = catalog::tiles(&json, ITEMS);
    if tiles.is_empty() {
        return Ok(Found::default());
    }
    Ok(vec![
        Block::Title(say!("Items"), None),
        Block::Grid(Tiles::Things, tiles),
    ]
    .into())
}

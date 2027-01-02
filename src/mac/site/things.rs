use super::address::Things;
use super::people::{found, with_cursor};
use super::picture::Kind;
use super::service::short;
use super::user::{id_of, small_head};
use super::*;
use crate::json::Json;
use crate::words::say;

const SITE: &str = "https://www.roblox.com";
const HATS: u32 = 8;
const PLACES: u32 = 9;
const BADGES: u32 = 21;
const PASSES: u32 = 34;

pub fn game_tiles(json: &Json) -> Vec<Tile> {
    let tile = |game: &Json| {
        let place = game.get("rootPlace").get("id").number() as u64;
        let visits = game.get("placeVisits").number();
        (place != 0).then(|| Tile {
            picture: (Kind::Game, game.get("id").number() as u64),
            title: game.get("name").text().trim().into(),
            about: say!("{} visits", short(visits)),
            action: Action::Go(Where::Game(place)),
        })
    };
    json.get("data").list().iter().filter_map(tile).collect()
}

pub fn badge_tiles(json: &Json) -> Vec<Tile> {
    let tile = |badge: &Json| {
        let id = badge.get("id").number() as u64;
        let game = badge.get("awardingUniverse").get("name").text();
        let game = if game.is_empty() {
            badge.get("awarder").get("name").text()
        } else {
            game
        };
        Tile {
            picture: (Kind::Badge, id),
            title: badge.get("name").text().into(),
            about: game.into(),
            action: Action::Go(Where::Badge(id)),
        }
    };
    json.get("data").list().iter().map(tile).collect()
}

fn wanted(page: &Where) -> Things {
    match page {
        Where::Inventory(_, Things::All) => Things::Asset(HATS),
        Where::Inventory(_, things) => *things,
        _ => Things::Asset(HATS),
    }
}

pub fn inventory_head(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    let mut blocks = small_head(id, page, service)?;
    let Ok(answer) = service.get("inventory", &format!("/v1/users/{id}/categories")) else {
        return Ok(blocks.into());
    };
    let now = wanted(page);
    let mut choices = vec![];
    let mut categories: Vec<&Json> = answer.get("categories").list().iter().collect();
    let order = [
        "Accessories",
        "Hair",
        "Tops",
        "Bottoms",
        "Shoes",
        "ClassicClothing",
        "Bundles",
        "Badges",
        "Passes",
    ];
    categories.sort_by_key(|category| {
        let name = category.get("categoryType").text();
        let place = order.iter().position(|other| *other == name);
        place.unwrap_or(order.len())
    });
    for category in categories {
        for item in category.get("items").list() {
            let number = item.get("id").number() as u32;
            let things = match item.get("type").text() {
                "AssetType" => Things::Asset(number),
                "Bundle" => Things::Bundle(number),
                _ => continue,
            };
            let label = item.get("displayName").text().to_string();
            let page = Where::Inventory(id, things);
            choices.push((label, Action::Go(page), things == now));
        }
    }
    blocks.push(Block::Choices(choices));
    Ok(blocks.into())
}

pub fn inventory(page: &Where, service: &Service, cursor: &str) -> Answer {
    let id = id_of(page, service)?;
    let answer = service.get_once("inventory", &format!("/v1/users/{id}/can-view-inventory"));
    if answer.is_ok_and(|answer| *answer.get("canView") == Json::Flag(false)) {
        let note = say!("This player keeps the inventory private.");
        return Ok(vec![Block::Note(note)].into());
    }
    let (json, kind, tiles) = match wanted(page) {
        Things::Asset(PLACES) => {
            let path = format!("/v2/users/{id}/games?accessFilter=Public&limit=30&sortOrder=Desc");
            let json = service.get("games", &with_cursor(path, cursor))?;
            let tiles = game_tiles(&json);
            (json, Tiles::Games, tiles)
        }
        Things::Asset(BADGES) => {
            let path = format!("/v1/users/{id}/badges?limit=30&sortOrder=Desc");
            let json = service.get("badges", &with_cursor(path, cursor))?;
            let tiles = badge_tiles(&json);
            (json, Tiles::Things, tiles)
        }
        Things::Asset(PASSES) => {
            let path = format!("/game-passes/v1/users/{id}/game-passes?count=100");
            let json = service.get("apis", &path)?;
            let tiles = pass_tiles(&json);
            (Json::Null, Tiles::Things, tiles)
        }
        Things::Bundle(kind) => {
            let path = format!("/v1/users/{id}/bundles/{kind}?limit=30&sortOrder=Desc");
            let json = service.get("catalog", &with_cursor(path, cursor))?;
            let tile = |bundle: &Json| {
                let id = bundle.get("id").number() as u64;
                Tile {
                    picture: (Kind::Bundle, id),
                    title: bundle.get("name").text().into(),
                    about: bundle.get("creator").get("name").text().into(),
                    action: Action::Go(Where::Item { id, bundle: true }),
                }
            };
            let tiles = json.get("data").list().iter().map(tile).collect();
            (json, Tiles::Things, tiles)
        }
        Things::Asset(kind) => {
            let path = format!("/v2/users/{id}/inventory/{kind}?limit=30&sortOrder=Desc");
            let json = service.get("inventory", &with_cursor(path, cursor))?;
            let tile = |thing: &Json| {
                let id = thing.get("assetId").number() as u64;
                let number = thing.get("serialNumber").number();
                Tile {
                    picture: (Kind::Asset, id),
                    title: thing.get("assetName").text().into(),
                    about: if number > 0.0 {
                        format!("#{number}")
                    } else {
                        String::new()
                    },
                    action: Action::Go(Where::Item { id, bundle: false }),
                }
            };
            let tiles = json.get("data").list().iter().map(tile).collect();
            (json, Tiles::Things, tiles)
        }
        Things::All => (Json::Null, Tiles::Things, vec![]),
    };
    if tiles.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("Nothing here yet."))].into());
    }
    Ok(found(&json, vec![Block::Grid(kind, tiles)]))
}

pub fn favorites_head(page: &Where, service: &Service, _: &str) -> Answer {
    let id = id_of(page, service)?;
    Ok(small_head(id, page, service)?.into())
}

pub fn favorites(page: &Where, service: &Service, cursor: &str) -> Answer {
    let id = id_of(page, service)?;
    let path = format!("/v2/users/{id}/favorite/games?limit=30&sortOrder=Desc");
    let json = service.get("games", &with_cursor(path, cursor))?;
    let tiles = game_tiles(&json);
    if tiles.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("Nothing here yet."))].into());
    }
    Ok(found(&json, vec![Block::Grid(Tiles::Games, tiles)]))
}

pub fn pass_tiles(json: &Json) -> Vec<Tile> {
    let tile = |pass: &Json| {
        let id = ["id", "gamePassId"]
            .map(|key| pass.get(key).number())
            .into_iter()
            .find(|id| *id > 0.0)
            .unwrap_or(0.0) as u64;
        let price = pass.get("price").number();
        let about = if *pass.get("isOwned") == Json::Flag(true) {
            say!("Yours")
        } else if price > 0.0 {
            say!("{} Robux", price)
        } else {
            String::new()
        };
        Tile {
            picture: (Kind::Pass, id),
            title: pass.get("name").text().trim().into(),
            about,
            action: Action::Go(Where::Pass(id)),
        }
    };
    json.get("gamePasses").list().iter().map(tile).collect()
}

pub fn passes_of(service: &Service, universe: u64) -> Result<Vec<Tile>, String> {
    let path =
        format!("/game-passes/v1/universes/{universe}/game-passes?passView=Full&pageSize=100");
    Ok(pass_tiles(&service.get("apis", &path)?))
}

pub fn badge(page: &Where, service: &Service, _: &str) -> Answer {
    let Where::Badge(id) = page else {
        return Ok(Found::default());
    };
    let badge = match service.get("apis", &format!("/badges/v1/badges/{id}")) {
        Ok(badge) => badge,
        Err(reason) => return Ok(vec![Block::Note(reason)].into()),
    };
    let name = badge.get("name").text().trim().to_string();
    if name.is_empty() {
        return Ok(vec![Block::Note(say!("Roblox does not know this badge."))].into());
    }
    let universe = badge.get("awardingUniverse");
    let game = universe.get("name").text().trim().to_string();
    let place = universe.get("rootPlaceId").number() as u64;
    let mut buttons = vec![];
    if place != 0 {
        buttons.push(Button::strong(
            say!("Play"),
            Action::Join(format!("roblox://placeId={place}")),
        ));
        buttons.push(Button::quiet(
            say!("See the game"),
            Action::Go(Where::Game(place)),
        ));
    }
    let head = Head {
        picture: Some((Kind::Badge, *id)),
        shape: Shape::Square,
        title: name,
        under: if game.is_empty() {
            String::new()
        } else {
            say!("by {}", game)
        },
        about: String::new(),
        numbers: vec![],
        buttons,
    };
    let mut blocks = vec![Block::Head(head)];
    let description = badge.get("description").text().trim().to_string();
    if !description.is_empty() {
        blocks.push(Block::Text(description));
    }
    Ok(blocks.into())
}

pub fn pass(page: &Where, service: &Service, _: &str) -> Answer {
    let Where::Pass(id) = page else {
        return Ok(Found::default());
    };
    let path = format!("/game-passes/v1/game-passes/{id}/product-info");
    let info = match service.get("apis", &path) {
        Ok(info) => info,
        Err(reason) => return Ok(vec![Block::Note(reason)].into()),
    };
    let universe = info.get("TargetId").number() as u64;
    if universe == 0 {
        return Ok(vec![Block::Note(say!("Roblox shows no page for this pass."))].into());
    }
    let price = info.get("Price").number();
    let about = if price > 0.0 {
        say!("{} Robux", price)
    } else {
        say!("Free")
    };
    let head = Head {
        picture: Some((Kind::Pass, *id)),
        shape: Shape::Square,
        title: say!("Game pass"),
        under: String::new(),
        about,
        numbers: vec![],
        buttons: vec![],
    };
    Ok(vec![Block::Head(head)].into())
}

pub fn passes(page: &Where, service: &Service, _: &str) -> Answer {
    let universe = game::universe_of(page, service)?;
    let tiles = passes_of(service, universe)?;
    if tiles.is_empty() {
        let note = say!("This game sells no passes.");
        return Ok(vec![Block::Note(note)].into());
    }
    let note = say!("Passes are bought on Roblox's own page.");
    Ok(vec![Block::Note(note), Block::Grid(Tiles::Things, tiles)].into())
}

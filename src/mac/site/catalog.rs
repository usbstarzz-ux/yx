use super::address::{category_word, encoded};
use super::block::Field;
use super::people::found;
use super::picture::Kind;
use super::service::short;
use super::*;
use crate::json::Json;
use crate::words::say;

const LIMIT: usize = 28;
const CATEGORIES: [&str; 5] = ["All", "Body", "Clothing", "Accessories", "AvatarAnimations"];

fn category_label(category: &str) -> String {
    match category {
        "Body" => say!("Body"),
        "Clothing" => say!("Clothing"),
        "Accessories" => say!("Accessories"),
        "AvatarAnimations" => say!("Animations"),
        _ => say!("All"),
    }
}

fn price_text(item: &Json) -> String {
    let lowest = item.get("lowestPrice").number();
    let plain = item.get("price").number();
    let price = if lowest > 0.0 { lowest } else { plain };
    if price <= 0.0 {
        return say!("Free");
    }
    if *item.get("hasResellers") == Json::Flag(true) && lowest > 0.0 && lowest != plain {
        return say!("From {} Robux", price);
    }
    say!("{} Robux", price)
}

pub fn tiles(json: &Json, most: usize) -> Vec<Tile> {
    let mut tiles = vec![];
    for item in json.get("data").list() {
        let id = item.get("id").number() as u64;
        if id == 0 {
            continue;
        }
        let bundle = item.get("itemType").text() == "Bundle";
        tiles.push(Tile {
            picture: (if bundle { Kind::Bundle } else { Kind::Asset }, id),
            title: item.get("name").text().trim().into(),
            about: price_text(item),
            action: Action::Go(Where::Item { id, bundle }),
        });
        if tiles.len() >= most {
            break;
        }
    }
    tiles
}

pub fn head(page: &Where, _: &Service, _: &str) -> Answer {
    let Where::Catalog { category, word } = page else {
        return Ok(Found::default());
    };
    let current = category_word(category).unwrap_or("All");
    let field = Block::Field(Field {
        slot: 0,
        label: String::new(),
        hint: say!("Search the catalog"),
        text: word.clone(),
        secret: false,
    });
    let choices = CATEGORIES
        .iter()
        .map(|name| {
            let action = Action::Go(Where::Catalog {
                category: (*name).into(),
                word: word.clone(),
            });
            (category_label(name), action, *name == current)
        })
        .collect();
    Ok(vec![
        Block::Title(say!("Catalog"), None),
        field,
        Block::Choices(choices),
    ]
    .into())
}

pub fn items(page: &Where, service: &Service, cursor: &str) -> Answer {
    let Where::Catalog { category, word } = page else {
        return Ok(Found::default());
    };
    let category = category_word(category).unwrap_or("All");
    let mut path = format!(
        "/v1/search/items/details?Category={}&Limit={}&SortType=0",
        encoded(category),
        LIMIT
    );
    let word = word.trim();
    if !word.is_empty() {
        path += &format!("&Keyword={}", encoded(word));
    }
    if !cursor.is_empty() {
        path += &format!("&cursor={}", encoded(cursor));
    }
    let json = service.get("catalog", &path)?;
    let tiles = tiles(&json, LIMIT);
    if tiles.is_empty() && cursor.is_empty() {
        return Ok(vec![Block::Note(say!("Nothing in the catalog matches that."))].into());
    }
    Ok(found(&json, vec![Block::Grid(Tiles::Things, tiles)]))
}

pub fn item_head(page: &Where, service: &Service, _: &str) -> Answer {
    let Where::Item { id, bundle } = page else {
        return Ok(Found::default());
    };
    let kind = if *bundle { "Bundle" } else { "Asset" };
    let path = format!("/v1/catalog/items/{id}/details?itemType={kind}");
    let item = service.get("catalog", &path)?;
    let name = item.get("name").text().trim().to_string();
    if name.is_empty() {
        return Ok(vec![Block::Note(say!("Roblox does not know this item."))].into());
    }
    let owned = *item.get("owned") == Json::Flag(true);
    let purchasable = *item.get("isPurchasable") == Json::Flag(true);
    let price = if item.get("lowestPrice").number() > 0.0 {
        item.get("lowestPrice").number()
    } else {
        item.get("price").number()
    };
    let about = if owned {
        say!("You own this.")
    } else if !purchasable {
        say!("Not for sale right now.")
    } else if price > 0.0 {
        say!("{} Robux", price)
    } else {
        say!("Free")
    };
    let creator = item.get("creatorName").text().trim().to_string();
    let creator_id = item.get("creatorTargetId").number() as u64;
    let mut buttons = vec![];
    if creator_id != 0 {
        let target = if item.get("creatorType").text() == "Group" {
            Where::Group(creator_id)
        } else {
            Where::Profile(creator_id)
        };
        buttons.push(Button::quiet(say!("Creator"), Action::Go(target)));
    }
    let head = Head {
        picture: Some((if *bundle { Kind::Bundle } else { Kind::Asset }, *id)),
        shape: Shape::Square,
        title: name,
        under: if creator.is_empty() {
            String::new()
        } else {
            say!("by {}", creator)
        },
        about,
        numbers: vec![(
            short(item.get("favoriteCount").number()),
            say!("favorites"),
            None,
        )],
        buttons,
    };
    let mut blocks = vec![Block::Head(head)];
    let description = item.get("description").text().trim();
    if !description.is_empty() {
        blocks.push(Block::Text(description.into()));
    }
    if *bundle {
        let contents = item.get("bundledItems").list();
        if !contents.is_empty() {
            blocks.push(Block::Title(
                say!("Includes {} items", contents.len()),
                None,
            ));
            for part in contents.iter().take(12) {
                blocks.push(Block::Row(Row {
                    title: part.get("name").text().trim().into(),
                    ..Row::default()
                }));
            }
        }
    }
    Ok(blocks.into())
}

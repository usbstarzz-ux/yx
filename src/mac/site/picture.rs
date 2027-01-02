use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::service::{list_of, Service};
use crate::graphics::codec::{self, Pic};
use crate::json::Json;
use crate::net::curl;

const AT_ONCE: usize = 20;
const LOADERS: usize = 3;
const TRIES: usize = 2;
const PATIENCE: f64 = 8.0;
const LARGEST_SIDE: i32 = 256;
const MOST_PICTURES: usize = 240;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Kind {
    Head,
    Game,
    Wide,
    Group,
    Asset,
    Badge,
    Pass,
    Bundle,
}

pub type Picture = (Kind, u64);

enum Slot {
    Asked,
    Missing,
    Here(Arc<Pic>),
}

static KNOWN: Mutex<Option<HashMap<Picture, Slot>>> = Mutex::new(None);

pub fn find(picture: Picture) -> Option<Arc<Pic>> {
    match KNOWN.lock().unwrap().as_ref()?.get(&picture)? {
        Slot::Here(pixels) => Some(pixels.clone()),
        _ => None,
    }
}

pub fn forget_all() {
    *KNOWN.lock().unwrap() = None;
}

fn make_room(known: &mut HashMap<Picture, Slot>, picture: Picture) {
    if known.contains_key(&picture) || known.len() < MOST_PICTURES {
        return;
    }
    let old = known
        .iter()
        .find(|(_, slot)| !matches!(slot, Slot::Asked))
        .map(|(picture, _)| *picture);
    if let Some(old) = old {
        known.remove(&old);
    }
}

fn keep(picture: Picture, slot: Slot) {
    if let Some(known) = KNOWN.lock().unwrap().as_mut() {
        make_room(known, picture);
        known.insert(picture, slot);
    }
}

fn question(kind: Kind, ids: &[u64]) -> String {
    let ids = list_of(ids);
    let small = "size=150x150&format=Png";
    match kind {
        Kind::Head => {
            format!(
                "/v1/users/avatar-headshot?userIds={ids}&size=100x100&format=Png&isCircular=false"
            )
        }
        Kind::Game => format!("/v1/games/icons?universeIds={ids}&size=128x128&format=Png"),
        Kind::Wide => format!(
            "/v1/games/multiget/thumbnails?universeIds={ids}&size=384x216&format=Png&countPerUniverse=1"
        ),
        Kind::Group => format!("/v1/groups/icons?groupIds={ids}&{small}"),
        Kind::Asset => format!("/v1/assets?assetIds={ids}&{small}"),
        Kind::Badge => format!("/v1/badges/icons?badgeIds={ids}&{small}"),
        Kind::Pass => format!("/v1/game-passes?gamePassIds={ids}&{small}"),
        Kind::Bundle => format!("/v1/bundles/thumbnails?bundleIds={ids}&{small}"),
    }
}

struct Answer {
    id: u64,
    address: String,
    comes_later: bool,
}

fn answers(json: &Json) -> Vec<Answer> {
    let read = |entry: &Json| {
        let wide = entry.get("thumbnails").list().first();
        let picture = wide.unwrap_or(entry);
        let id = match wide {
            Some(_) => entry.get("universeId"),
            None => entry.get("targetId"),
        };
        Answer {
            id: id.number() as u64,
            address: picture.get("imageUrl").text().into(),
            comes_later: picture.get("state").text() == "Pending",
        }
    };
    json.get("data").list().iter().map(read).collect()
}

fn load(address: &str) -> Option<Pic> {
    let (head, body) = curl::get(address, vec![], PATIENCE).ok()?;
    let picture = codec::read(&body).filter(|_| head.status == 200)?;
    let side = picture.w.max(picture.h);
    if side <= LARGEST_SIDE {
        return Some(picture);
    }
    let fit = |length: i32| (length * LARGEST_SIDE / side).max(1);
    Some(picture.resized(fit(picture.w), fit(picture.h)))
}

fn load_all(service: &Service, kind: Kind, mut ids: Vec<u64>, changed: &(dyn Fn() + Sync)) {
    for round in 0..TRIES {
        if ids.is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1200 * round as u64));
        let Ok(json) = service.get("thumbnails", &question(kind, &ids)) else {
            continue;
        };
        let answers = answers(&json);
        let later: Vec<u64> = answers
            .iter()
            .filter(|answer| answer.comes_later)
            .map(|answer| answer.id)
            .collect();
        let work = Mutex::new(answers.into_iter().filter(|answer| !answer.comes_later));
        std::thread::scope(|scope| {
            for _ in 0..LOADERS {
                scope.spawn(|| loop {
                    let Some(answer) = work.lock().unwrap().next() else {
                        return;
                    };
                    let slot = match load(&answer.address) {
                        Some(picture) => Slot::Here(Arc::new(picture)),
                        None => Slot::Missing,
                    };
                    keep((kind, answer.id), slot);
                    changed();
                });
            }
        });
        ids = later;
    }
    for id in ids {
        keep((kind, id), Slot::Missing);
    }
}

pub fn want(
    service: &Arc<Service>,
    pictures: &[Picture],
    changed: impl Fn() + Clone + Send + Sync + 'static,
) {
    let mut kinds: HashMap<Kind, Vec<u64>> = HashMap::new();
    {
        let mut known = KNOWN.lock().unwrap();
        let known = known.get_or_insert_default();
        for picture in pictures {
            if !known.contains_key(picture) {
                make_room(known, *picture);
                known.insert(*picture, Slot::Asked);
                kinds.entry(picture.0).or_default().push(picture.1);
            }
        }
    }
    for (kind, ids) in kinds {
        for some in ids.chunks(AT_ONCE) {
            let (service, some, changed) = (service.clone(), some.to_vec(), changed.clone());
            std::thread::spawn(move || load_all(&service, kind, some, &changed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_name_their_pictures() {
        let json = Json::read(
            r#"{"data":[
                {"targetId":5,"state":"Completed","imageUrl":"https://a/1"},
                {"targetId":6,"state":"Pending","imageUrl":null},
                {"universeId":7,"error":null,"thumbnails":[
                    {"targetId":70,"state":"Completed","imageUrl":"https://a/2"}]}]}"#,
        )
        .unwrap();
        let list: Vec<_> = answers(&json)
            .into_iter()
            .map(|answer| (answer.id, answer.address, answer.comes_later))
            .collect();
        assert_eq!(
            list,
            [
                (5, "https://a/1".to_string(), false),
                (6, String::new(), true),
                (7, "https://a/2".to_string(), false)
            ]
        );
    }
}

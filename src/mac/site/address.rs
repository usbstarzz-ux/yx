const SITES: [&str; 3] = [
    "https://www.roblox.com/",
    "https://web.roblox.com/",
    "https://roblox.com/",
];
pub const ME: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Circle {
    Friends,
    Followers,
    Following,
    Requests,
}

impl Circle {
    fn word(self) -> &'static str {
        match self {
            Circle::Friends => "friends",
            Circle::Followers => "followers",
            Circle::Following => "following",
            Circle::Requests => "friend-requests",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Things {
    All,
    Asset(u32),
    Bundle(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Where {
    Profile(u64),
    People(u64, Circle),
    Search(String),
    Find(String),
    Home(String),
    Catalog { category: String, word: String },
    Item { id: u64, bundle: bool },
    Login,
    Inventory(u64, Things),
    Favorites(u64),
    Game(u64),
    Store(u64),
    Servers(u64),
    Group(u64),
    Groups(u64),
    Badge(u64),
    Pass(u64),
}

pub fn category_word(text: &str) -> Option<&'static str> {
    match text.to_ascii_lowercase().as_str() {
        "all" | "all items" | "1" => Some("All"),
        "body" | "18" => Some("Body"),
        "clothing" | "3" => Some("Clothing"),
        "accessories" | "11" => Some("Accessories"),
        "animations" | "avataranimations" | "12" => Some("AvatarAnimations"),
        _ => None,
    }
}

fn query_value(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| decoded(value))
}

fn is_language(step: &str) -> bool {
    let mut parts = step.split('-');
    let all_letters = |part: &str| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic());
    parts.next().is_some_and(all_letters)
        && parts.next().is_none_or(all_letters)
        && parts.next().is_none()
}

pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = bytes
            .get(at + 1..at + 3)
            .filter(|_| bytes[at] == b'%')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        match code {
            Some(code) => {
                result.push(code);
                at += 3;
            }
            None => {
                result.push(if bytes[at] == b'+' { b' ' } else { bytes[at] });
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

pub fn encoded(text: &str) -> String {
    let mut result = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            result.push(byte as char);
        } else {
            result += &format!("%{byte:02X}");
        }
    }
    result
}

impl Where {
    pub fn has_extras(&self) -> bool {
        matches!(
            self,
            Where::Profile(_) | Where::Game(_) | Where::Group(_) | Where::Find(_)
        )
    }

    pub fn read(page: &str) -> Option<Where> {
        let rest = SITES.iter().find_map(|site| page.strip_prefix(site))?;
        let (rest, mark) = rest.split_once('#').unwrap_or((rest, ""));
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let mark = mark.trim_start_matches(['!', '/']);
        let mark = mark.split(['?', '/']).next().unwrap_or("");
        let steps: Vec<&str> = path.split('/').filter(|step| !step.is_empty()).collect();
        Where::find(&steps, query, mark).or_else(|| {
            let (first, rest) = steps.split_first()?;
            is_language(first).then(|| Where::find(rest, query, mark))?
        })
    }

    fn find(steps: &[&str], query: &str, mark: &str) -> Option<Where> {
        let circle = match mark {
            "followers" => Circle::Followers,
            "following" => Circle::Following,
            "friend-requests" => Circle::Requests,
            _ => Circle::Friends,
        };
        let id = |step: &str| step.parse::<u64>().ok().filter(|id| *id != 0);
        Some(match steps {
            [] => Where::Home(query_value(query, "sortId").unwrap_or_default()),
            ["login", ..] => Where::Login,
            ["home", ..] | ["charts", ..] | ["games"] => {
                Where::Home(query_value(query, "sortId").unwrap_or_default())
            }
            ["discover", ..] => Where::Home(query_value(query, "sortId").unwrap_or_default()),
            ["catalog"] => Where::Catalog {
                category: query_value(query, "category")
                    .and_then(|word| category_word(&word))
                    .unwrap_or("All")
                    .into(),
                word: query_value(query, "keyword").unwrap_or_default(),
            },
            ["catalog", item, ..] => Where::Item {
                id: id(item)?,
                bundle: false,
            },
            ["bundles", item, ..] => Where::Item {
                id: id(item)?,
                bundle: true,
            },
            ["users", "profile"] => Where::Profile(ME),
            ["users", "friends"] => Where::People(ME, circle),
            ["users", "inventory"] => Where::Inventory(ME, Things::All),
            ["users", "favorites"] => Where::Favorites(ME),
            ["users", user, "profile"] => Where::Profile(id(user)?),
            ["users", user, "friends"] => Where::People(id(user)?, circle),
            ["users", user, "inventory", ..] => Where::Inventory(id(user)?, Things::All),
            ["users", user, "favorites", ..] => Where::Favorites(id(user)?),
            ["search", "users"] => Where::Search(query_value(query, "keyword").unwrap_or_default()),
            ["search"] | ["search", "games"] => {
                Where::Find(query_value(query, "keyword").unwrap_or_default())
            }
            ["games", "servers-section" | "servers-section-preopen-create-vip", game] => {
                Where::Servers(id(game)?)
            }
            ["games", "store-section", game] => Where::Store(id(game)?),
            ["badges", badge, ..] => Where::Badge(id(badge)?),
            ["game-pass", pass, ..] => Where::Pass(id(pass)?),
            ["games", place] | ["games", place, _] => Where::Game(id(place)?),
            ["communities" | "groups", group, ..] if !["store", "forums"].contains(&mark) => {
                Where::Group(id(group)?)
            }
            ["my", "communities" | "groups"] => Where::Groups(ME),
            _ => return None,
        })
    }

    pub fn address(&self) -> String {
        let user = |id: &u64, page: &str| match *id {
            ME => format!("users/{page}"),
            id => format!("users/{id}/{page}"),
        };
        let path = match self {
            Where::Profile(id) => user(id, "profile"),
            Where::People(id, circle) => format!("{}#!/{}", user(id, "friends"), circle.word()),
            Where::Search(word) => format!("search/users?keyword={}", encoded(word)),
            Where::Find(word) => format!("search?keyword={}", encoded(word)),
            Where::Home(sort) if sort.is_empty() => "home".into(),
            Where::Home(sort) => format!("discover?sortId={}", encoded(sort)),
            Where::Catalog { category, word } => {
                let mut path = "catalog".to_string();
                if category != "All" {
                    path += &format!("?category={}", encoded(category));
                    if !word.is_empty() {
                        path += &format!("&keyword={}", encoded(word));
                    }
                } else if !word.is_empty() {
                    path += &format!("?keyword={}", encoded(word));
                }
                path
            }
            Where::Item { id, bundle: false } => format!("catalog/{id}"),
            Where::Item { id, bundle: true } => format!("bundles/{id}"),
            Where::Login => "login".into(),
            Where::Inventory(id, _) => user(id, "inventory"),
            Where::Favorites(id) => user(id, "favorites"),
            Where::Game(place) => format!("games/{place}"),
            Where::Store(game) => format!("games/store-section/{game}"),
            Where::Servers(game) => format!("games/servers-section/{game}"),
            Where::Group(id) => format!("communities/{id}"),
            Where::Groups(ME) => "my/communities".into(),
            Where::Groups(id) => user(id, "profile"),
            Where::Badge(id) => format!("badges/{id}"),
            Where::Pass(id) => format!("game-pass/{id}"),
        };
        format!("{}{path}", SITES[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_that_yx_draws_itself() {
        for (page, wanted) in [
            ("", Some(Where::Home(String::new()))),
            ("users/15/profile", Some(Where::Profile(15))),
            ("de/users/15/profile?x=1", Some(Where::Profile(15))),
            ("pt-br/users/15/profile/", Some(Where::Profile(15))),
            ("users/profile", Some(Where::Profile(ME))),
            ("users/15/friends", Some(Where::People(15, Circle::Friends))),
            (
                "users/15/friends#!/followers",
                Some(Where::People(15, Circle::Followers)),
            ),
            (
                "users/friends#!/friend-requests",
                Some(Where::People(ME, Circle::Requests)),
            ),
            (
                "users/15/inventory/#!/hats",
                Some(Where::Inventory(15, Things::All)),
            ),
            ("users/15/favorites#!/places", Some(Where::Favorites(15))),
            (
                "search/users?keyword=two+words%21",
                Some(Where::Search("two words!".into())),
            ),
            (
                "search?keyword=two+words%21",
                Some(Where::Find("two words!".into())),
            ),
            (
                "search/games?keyword=parkour",
                Some(Where::Find("parkour".into())),
            ),
            ("home", Some(Where::Home(String::new()))),
            (
                "discover?sortId=top-trending",
                Some(Where::Home("top-trending".into())),
            ),
            ("games", Some(Where::Home(String::new()))),
            ("games/servers-section/123", Some(Where::Servers(123))),
            (
                "games/servers-section-preopen-create-vip/9/",
                Some(Where::Servers(9)),
            ),
            ("games/servers-section/x", None),
            ("games/store-section/123", Some(Where::Store(123))),
            ("games/123/a-name", Some(Where::Game(123))),
            ("communities/7/Roblox", Some(Where::Group(7))),
            ("groups/7", Some(Where::Group(7))),
            ("communities/7#!/forums/1", None),
            ("my/communities", Some(Where::Groups(ME))),
            ("users/0/profile", None),
            (
                "catalog",
                Some(Where::Catalog {
                    category: "All".into(),
                    word: String::new(),
                }),
            ),
            (
                "catalog?category=accessories&keyword=hat",
                Some(Where::Catalog {
                    category: "Accessories".into(),
                    word: "hat".into(),
                }),
            ),
            (
                "catalog?Category=11&Keyword=hat",
                Some(Where::Catalog {
                    category: "Accessories".into(),
                    word: "hat".into(),
                }),
            ),
            (
                "catalog/1",
                Some(Where::Item {
                    id: 1,
                    bundle: false,
                }),
            ),
            (
                "bundles/2",
                Some(Where::Item {
                    id: 2,
                    bundle: true,
                }),
            ),
            ("login", Some(Where::Login)),
        ] {
            assert_eq!(
                Where::read(&format!("{}{page}", SITES[0])),
                wanted,
                "{page}"
            );
        }
        assert_eq!(Where::read("https://example.org/users/1/profile"), None);
    }

    #[test]
    fn addresses_can_be_read_again() {
        for page in [
            Where::Profile(5),
            Where::People(5, Circle::Following),
            Where::People(ME, Circle::Requests),
            Where::Search("a b&c=ö".into()),
            Where::Find("a b&c=ö".into()),
            Where::Home(String::new()),
            Where::Home("top-trending".into()),
            Where::Catalog {
                category: "Accessories".into(),
                word: "a b&c=ö".into(),
            },
            Where::Catalog {
                category: "All".into(),
                word: String::new(),
            },
            Where::Item {
                id: 5,
                bundle: false,
            },
            Where::Item {
                id: 5,
                bundle: true,
            },
            Where::Login,
            Where::Inventory(5, Things::All),
            Where::Favorites(ME),
            Where::Game(5),
            Where::Store(5),
            Where::Servers(5),
            Where::Group(5),
            Where::Groups(ME),
        ] {
            assert_eq!(Where::read(&page.address()), Some(page));
        }
    }
}

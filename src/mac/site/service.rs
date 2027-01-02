use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use super::address::ME;
use crate::json::Json;
use crate::mac::net::cookies::{self, Cookie, Jar};
use crate::net::curl::{self, Body, Failure, Request, Response};
use crate::net::game;
use crate::words::say;

const PATIENCE: f64 = 12.0;
const LARGEST_ANSWER: usize = 16 << 20;
const REFUSED: i64 = 403;
const TOO_MANY: i64 = 429;
const LONGEST_PAUSE: f64 = 6.0;

static TOKEN: Mutex<String> = Mutex::new(String::new());

type Answer = Arc<Mutex<Option<Result<Json, String>>>>;

pub struct Service {
    more_cookies: Vec<Cookie>,
    me: OnceLock<u64>,
    known: Mutex<HashMap<String, Answer>>,
}

fn address(host: &str, path: &str) -> String {
    if let Ok(site) = std::env::var("YX_SITES") {
        return format!("{site}/{host}{path}");
    }
    if host == "games" {
        return game::site() + path;
    }
    format!("https://{host}.roblox.com{path}")
}

fn jar() -> Arc<Jar> {
    cookies::shared_jar()
}

impl Service {
    pub fn new(more_cookies: Vec<Cookie>) -> Service {
        Service {
            more_cookies,
            me: OnceLock::new(),
            known: Mutex::default(),
        }
    }

    pub fn me(&self) -> Result<u64, String> {
        if let Some(me) = self.me.get() {
            return Ok(*me);
        }
        let answer = self.get("users", "/v1/users/authenticated")?;
        Ok(*self.me.get_or_init(|| answer.get("id").number() as u64))
    }

    pub fn user(&self, id: u64) -> Result<u64, String> {
        if id == ME {
            self.me()
        } else {
            Ok(id)
        }
    }

    pub fn is_me(&self, id: u64) -> bool {
        self.me().is_ok_and(|me| me == id)
    }

    pub fn signed_in(&self) -> bool {
        self.cookies_for("https://www.roblox.com/")
            .iter()
            .any(|cookie| cookie.name == ".ROBLOSECURITY" && !cookie.value.is_empty())
    }

    pub fn sign_out(&self) {
        jar().remove(|cookie| cookie.name == ".ROBLOSECURITY");
    }

    pub fn login(&self, username: &str, password: &str) -> Result<(), String> {
        let body = format!(
            "{{\"ctype\":\"Username\",\"cvalue\":{},\"password\":{}}}",
            quoted(username.trim()),
            quoted(password)
        );
        let (head, answer) = self.request("POST", "auth", "/v2/login", &body)?;
        if head
            .headers
            .iter()
            .any(|(name, _)| name.to_ascii_lowercase().starts_with("rblx-challenge"))
        {
            return Err(say!(
                "Roblox wants a security check first. Please complete it on roblox.com and try again."
            ));
        }
        let text = String::from_utf8_lossy(&answer);
        let json = Json::read(text.trim());
        if (200..=299).contains(&head.status) {
            let json = json.ok_or_else(|| say!("Roblox gave an answer that makes no sense."))?;
            if let Some(message) = error_message(&json) {
                return Err(message);
            }
            let needs_step = match json.get("twoStepVerificationData") {
                Json::Null => false,
                Json::List(list) => !list.is_empty(),
                Json::Map(map) => !map.is_empty(),
                Json::Text(text) => !text.is_empty(),
                Json::Number(number) => *number != 0.0,
                Json::Flag(flag) => *flag,
            };
            if needs_step {
                return Err(say!(
                    "Roblox wants a security check first. Please complete it on roblox.com and try again."
                ));
            }
            return Ok(());
        }
        if let Some(message) = json.as_ref().and_then(error_message) {
            return Err(message);
        }
        match head.status {
            401 | REFUSED => Err(say!("Incorrect username or password.")),
            404 => Err(say!("Roblox does not know this page.")),
            TOO_MANY => Err(say!("Roblox wants a short break before the next look.")),
            status => Err(say!("Roblox answered with error {}.", status)),
        }
    }

    pub fn get(&self, host: &str, path: &str) -> Result<Json, String> {
        self.send("GET", host, path, "")
    }

    pub fn get_once(&self, host: &str, path: &str) -> Result<Json, String> {
        let name = format!("{host}{path}");
        let answer = self.known.lock().unwrap().entry(name).or_default().clone();
        let mut answer = answer.lock().unwrap();
        answer.get_or_insert_with(|| self.get(host, path)).clone()
    }

    pub fn post(&self, host: &str, path: &str, body: &str) -> Result<Json, String> {
        self.send("POST", host, path, body)
    }

    pub fn delete(&self, host: &str, path: &str) -> Result<Json, String> {
        self.send("DELETE", host, path, "")
    }

    fn cookies_for(&self, url: &str) -> Vec<Cookie> {
        let mut known = jar().matching(url);
        for cookie in self.more_cookies.iter().filter(|cookie| cookie.fits(url)) {
            if known.iter().all(|other| other.name != cookie.name) {
                known.push(cookie.clone());
            }
        }
        known
    }

    fn send(&self, method: &str, host: &str, path: &str, body: &str) -> Result<Json, String> {
        let (head, answer) = self.request(method, host, path, body)?;
        understood(&head, answer)
    }

    fn request(
        &self,
        method: &str,
        host: &str,
        path: &str,
        body: &str,
    ) -> Result<(Response, Vec<u8>), String> {
        let url = address(host, path);
        let changes_something = method != "GET";
        let mut tries = 0;
        loop {
            tries += 1;
            let mut headers = vec![(
                "User-Agent".to_string(),
                concat!("yx/", env!("CARGO_PKG_VERSION")).to_string(),
            )];
            let known = self.cookies_for(&url);
            if !known.is_empty() {
                headers.push(("Cookie".into(), cookies::header(&known)));
            }
            let token = TOKEN.lock().unwrap().clone();
            if changes_something {
                headers.push(("X-CSRF-TOKEN".into(), token.clone()));
                headers.push(("Content-Type".into(), "application/json".into()));
            }
            let request = Request {
                url: url.clone(),
                method: method.into(),
                headers,
                body: if changes_something {
                    Body::Bytes(Box::new(body.as_bytes().to_vec()))
                } else {
                    Body::None
                },
                idle: PATIENCE,
                total: PATIENCE,
            };
            let (head, answer) =
                curl::ask(request, LARGEST_ANSWER).map_err(|failure| match failure {
                    Failure::Timeout => say!("Roblox did not answer in time."),
                    _ => say!("Roblox cannot be reached."),
                })?;
            jar().from_response(&head, &url);
            let new_token = head.get("x-csrf-token").filter(|new| *new != token);
            if let Some(new) = new_token.filter(|_| head.status == REFUSED && tries == 1) {
                *TOKEN.lock().unwrap() = new.to_string();
                continue;
            }
            if let Some(pause) = pause_before_the_next_try(&head).filter(|_| tries < 3) {
                if !changes_something {
                    std::thread::sleep(pause);
                    continue;
                }
            }
            return Ok((head, answer));
        }
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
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

fn error_message(json: &Json) -> Option<String> {
    let error = json.get("errors").list().first();
    let message = match error {
        Some(error) => error.get("message").text().trim(),
        None => json.get("message").text().trim(),
    };
    if message.is_empty() {
        return None;
    }
    let code = error.map_or(0.0, |error| error.get("code").number());
    if code == 1.0
        && message
            .to_ascii_lowercase()
            .contains("incorrect username or password")
    {
        return Some(say!("Incorrect username or password."));
    }
    Some(message.to_string())
}

fn pause_before_the_next_try(head: &Response) -> Option<Duration> {
    let seconds = head.get("retry-after").and_then(|text| text.parse().ok());
    let seconds: f64 = seconds.unwrap_or(2.0);
    (head.status == TOO_MANY && seconds <= LONGEST_PAUSE)
        .then(|| Duration::from_secs_f64(seconds.max(0.5)))
}

fn understood(head: &Response, body: Vec<u8>) -> Result<Json, String> {
    let wants_a_check = head
        .headers
        .iter()
        .any(|(name, _)| name.to_ascii_lowercase().starts_with("rblx-challenge"));
    match head.status {
        200..=299 if body.iter().all(u8::is_ascii_whitespace) => Ok(Json::Null),
        200..=299 => String::from_utf8(body)
            .ok()
            .and_then(|text| Json::read(&text))
            .ok_or_else(|| say!("Roblox gave an answer that makes no sense.")),
        401 => Err(say!("Roblox shows this only when you are signed in.")),
        REFUSED if wants_a_check => Err(say!(
            "Roblox wants a security check first. Please complete it on roblox.com and try again."
        )),
        REFUSED => Err(say!("Roblox does not allow this.")),
        404 => Err(say!("Roblox does not know this page.")),
        TOO_MANY => Err(say!("Roblox wants a short break before the next look.")),
        status => Err(say!("Roblox answered with error {}.", status)),
    }
}

pub fn short(number: f64) -> String {
    for (size, letter) in [(1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if number >= size {
            let part = number / size;
            let tenths = (part * 10.0).floor() / 10.0;
            return if part < 10.0 && tenths.fract() > 0.01 {
                format!("{tenths:.1}{letter}")
            } else {
                format!("{:.0}{letter}", part.floor())
            };
        }
    }
    format!("{number:.0}")
}

pub fn day(time: &str) -> String {
    time.split('T').next().unwrap_or("").to_string()
}

pub fn list_of(ids: &[u64]) -> String {
    let ids: Vec<_> = ids.iter().map(u64::to_string).collect();
    ids.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: i64, headers: &[(&str, &str)], body: &str) -> Result<Json, String> {
        let pair = |(name, value): &(&str, &str)| (name.to_string(), value.to_string());
        let head = Response {
            status,
            headers: headers.iter().map(pair).collect(),
        };
        understood(&head, body.as_bytes().to_vec())
    }

    #[test]
    fn answers_are_understood() {
        assert_eq!(answer(200, &[], " "), Ok(Json::Null));
        assert!(answer(200, &[], "{\"a\":1}").is_ok_and(|json| json.get("a").number() == 1.0));
        assert!(answer(200, &[], "<html>").is_err());
        let plain = answer(403, &[], "{}").unwrap_err();
        let check = answer(403, &[("Rblx-Challenge-Id", "x")], "{}").unwrap_err();
        assert!(check.contains("security check") && plain != check);
    }

    #[test]
    fn short_pauses_are_waited_for() {
        let head = |status, pause: &str| Response {
            status,
            headers: vec![("Retry-After".to_string(), pause.to_string())],
        };
        let pause = |status, text| pause_before_the_next_try(&head(status, text));
        assert_eq!(pause(TOO_MANY, "5"), Some(Duration::from_secs(5)));
        assert_eq!(pause(TOO_MANY, "?"), Some(Duration::from_secs(2)));
        assert_eq!(pause(TOO_MANY, "600"), None);
        assert_eq!(pause(200, "5"), None);
    }

    #[test]
    fn large_numbers_are_short() {
        for (number, text) in [
            (0.0, "0"),
            (999.0, "999"),
            (1000.0, "1K"),
            (1250.0, "1.2K"),
            (13_585_580.0, "13M"),
            (46_078_064_039.0, "46B"),
        ] {
            assert_eq!(short(number), text);
        }
        assert_eq!(day("2006-03-08T17:17:52.9Z"), "2006-03-08");
    }
}

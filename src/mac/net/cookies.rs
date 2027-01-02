use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::files::{data_dir, write_private};
use crate::mac::objc::*;
use crate::msg;
use crate::net::curl::Response;

#[derive(Clone, Default, PartialEq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub version: u32,
    pub same_site: String,
    pub created: i64,
    pub comment: String,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn split_url(url: &str) -> (String, String, String) {
    let (text, rest) = url.split_once("://").unwrap_or(("", url));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let a = &rest[..end];
    let a = a.rsplit_once('@').map_or(a, |x| x.1);
    let h = if a.starts_with('[') {
        a.split(']').next().unwrap().trim_start_matches('[')
    } else {
        a.split(':').next().unwrap()
    };
    let path = rest[end..].split(['?', '#']).next().unwrap();
    (
        text.to_ascii_lowercase(),
        h.to_ascii_lowercase(),
        if path.is_empty() {
            "/".into()
        } else {
            path.into()
        },
    )
}

fn is_number(h: &str) -> bool {
    h.contains(':') || h.split('.').count() == 4 && h.split('.').all(|p| p.parse::<u8>().is_ok())
}

pub fn date(text: &str) -> Option<i64> {
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    for w in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == ':'))
        .filter(|w| !w.is_empty())
    {
        let name: String = w.chars().take_while(|c| c.is_ascii_digit()).collect();
        if time.is_none() && w.contains(':') {
            let p: Vec<i64> = w.split(':').map(|x| x.parse().unwrap_or(99)).collect();
            if p.len() == 3 {
                time = Some((p[0], p[1], p[2]));
            }
            continue;
        }
        if day.is_none() && (1..=2).contains(&name.len()) {
            day = name.parse::<i64>().ok();
            continue;
        }
        if month.is_none() && w.len() >= 3 {
            if let Some(m) = w.get(..3).and_then(|w| {
                [
                    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov",
                    "dec",
                ]
                .iter()
                .position(|m| m.eq_ignore_ascii_case(w))
            }) {
                month = Some(m as i64 + 1);
                continue;
            }
        }
        if year.is_none() && (name.len() == 2 || name.len() == 4) {
            year = name.parse::<i64>().ok().map(|y| {
                if y < 70 {
                    y + 2000
                } else if y < 100 {
                    y + 1900
                } else {
                    y
                }
            });
        }
    }
    let ((h, mi, s), d, m, y) = (time?, day?, month?, year?);
    if h > 23 || mi > 59 || s > 60 || !(1..=31).contains(&d) || y < 1601 {
        return None;
    }

    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(
        (era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468) * 86400
            + h * 3600
            + mi * 60
            + s,
    )
}

pub fn split_joined(h: &str) -> Vec<&str> {
    let mut list = vec![];
    let mut from = 0;
    for (i, _) in h.match_indices(',') {
        let rest = h[i + 1..].trim_start();
        let end = rest.find(['=', ';', ',']).unwrap_or(rest.len());
        if rest[end..].starts_with('=') && end > 0 && !rest[..end].contains([' ', '\t']) {
            list.push(h[from..i].trim());
            from = i + 1;
        }
    }
    list.push(h[from..].trim());
    list
}

pub fn parse(h: &str, url: &str) -> Option<Cookie> {
    let (scheme, host, path) = split_url(url);
    let mut parts = h.split(';');
    let (name, value) = parts.next()?.split_once('=')?;
    let mut cookie = Cookie {
        name: name.trim().into(),
        value: value.trim().into(),
        created: now(),
        ..Default::default()
    };
    if cookie.name.is_empty() {
        return None;
    }
    let mut age = None;
    for p in parts {
        let (key, v) = p.split_once('=').unwrap_or((p, ""));
        let v = v.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "expires" => cookie.expires = date(v),
            "max-age" => age = v.parse::<i64>().ok(),
            "secure" => cookie.secure = true,
            "httponly" => cookie.http_only = true,
            "samesite" => cookie.same_site = v.to_ascii_lowercase(),
            "version" => cookie.version = v.parse().unwrap_or(0),
            "comment" => cookie.comment = v.into(),
            "domain" => cookie.domain = v.trim_start_matches('.').to_ascii_lowercase(),
            "path" if v.starts_with('/') => cookie.path = v.into(),
            _ => {}
        }
    }
    if let Some(a) = age {
        cookie.expires = Some(if a <= 0 {
            0
        } else {
            cookie.created.saturating_add(a)
        });
    }
    if cookie.domain.is_empty() || cookie.domain == host {
        cookie.domain = if cookie.domain.is_empty() || is_number(&host) {
            host.clone()
        } else {
            format!(".{host}")
        };
    } else {
        if is_number(&host)
            || !cookie.domain.contains('.')
            || !host.ends_with(&format!(".{}", cookie.domain))
        {
            return None;
        }
        cookie.domain.insert(0, '.');
    }
    if cookie.path.is_empty() {
        cookie.path = path
            .rfind('/')
            .filter(|i| *i > 0)
            .map_or("/".into(), |i| path[..i].into());
    }
    if cookie.secure && scheme == "http" && host != "localhost" && !is_number(&host) {
        return None;
    }
    Some(cookie)
}

impl Cookie {
    pub fn fits(&self, url: &str) -> bool {
        let (scheme, host, path) = split_url(url);
        let rest = self.domain.trim_start_matches('.');
        let sub = self.domain.starts_with('.')
            && host.len() > rest.len()
            && host.ends_with(rest)
            && host.as_bytes()[host.len() - rest.len() - 1] == b'.';
        (host == rest || sub)
            && (path == self.path
                || path.starts_with(&self.path)
                    && (self.path.ends_with('/')
                        || path.as_bytes().get(self.path.len()) == Some(&b'/')))
            && (!self.secure || scheme == "https")
            && !self.old()
    }

    fn old(&self) -> bool {
        self.expires.is_some_and(|e| e <= now())
    }

    fn same(&self, cookie: &Cookie) -> bool {
        self.name == cookie.name
            && self.path == cookie.path
            && self
                .domain
                .trim_start_matches('.')
                .eq_ignore_ascii_case(cookie.domain.trim_start_matches('.'))
    }
}

pub fn header(cookies: &[Cookie]) -> String {
    cookies
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ")
}

#[derive(Default)]
pub struct Jar {
    list: Mutex<Vec<Cookie>>,
    file: Option<PathBuf>,
    pub policy: std::sync::atomic::AtomicU32,
}

const FIELDS: usize = 11;

impl Jar {
    pub fn open(file: PathBuf) -> Jar {
        let list = std::fs::read_to_string(&file)
            .map(|text| {
                text.lines()
                    .filter_map(read_line)
                    .filter(|c| !c.old())
                    .collect()
            })
            .unwrap_or_default();
        Jar {
            list: Mutex::new(list),
            file: Some(file),
            policy: 0.into(),
        }
    }

    fn save(&self, cookies: &[Cookie]) {
        if let Some(file) = &self.file {
            let text: String = cookies
                .iter()
                .filter(|c| c.expires.is_some())
                .map(write_line)
                .collect();
            if let Err(e) = write_private(file, text.as_bytes(), false) {
                eprintln!("yx: the cookies could not be saved: {e}");
            }
        }
    }

    pub fn all(&self) -> Vec<Cookie> {
        let mut l = self.list.lock().unwrap();
        l.retain(|c| !c.old());
        l.clone()
    }

    pub fn matching(&self, url: &str) -> Vec<Cookie> {
        let mut l: Vec<Cookie> = self.all().into_iter().filter(|c| c.fits(url)).collect();
        l.sort_by_key(|c| (std::cmp::Reverse(c.path.len()), c.created));
        l
    }

    pub fn set(&self, new: Vec<Cookie>) {
        if new.is_empty() || self.policy.load(crate::order::Relaxed) == 1 {
            return;
        }
        let mut l = self.list.lock().unwrap();
        let mut keep = false;
        for mut cookie in new {
            if let Some(i) = l.iter().position(|o| o.same(&cookie)) {
                let o = l.remove(i);
                cookie.created = o.created;
                if o == cookie {
                    l.insert(i, o);
                    continue;
                }
                keep |= o.expires.is_some();
            }
            keep |= cookie.expires.is_some() && !cookie.old();
            if !cookie.old() {
                l.push(cookie);
            }
        }
        if keep {
            self.save(&l);
        }
    }

    pub fn remove(&self, f: impl Fn(&Cookie) -> bool) {
        let mut l = self.list.lock().unwrap();
        let mut keep = false;
        l.retain(|cookie| {
            let r = f(cookie);
            keep |= r && cookie.expires.is_some();
            !r
        });
        if keep {
            self.save(&l);
        }
    }

    pub fn from_response(&self, response: &Response, url: &str) {
        self.set(
            response
                .headers
                .iter()
                .filter(|h| h.0.eq_ignore_ascii_case("set-cookie"))
                .filter_map(|h| parse(&h.1, url))
                .collect(),
        );
    }
}

fn write_line(cookie: &Cookie) -> String {
    let f = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let lines: [String; FIELDS] = [
        f(&cookie.domain),
        f(&cookie.path),
        f(&cookie.name),
        f(&cookie.value),
        cookie.expires.unwrap_or(0).to_string(),
        (cookie.secure as u8).to_string(),
        (cookie.http_only as u8).to_string(),
        cookie.version.to_string(),
        f(&cookie.same_site),
        cookie.created.to_string(),
        f(&cookie.comment),
    ];
    lines.join("\t") + "\n"
}

fn read_line(line: &str) -> Option<Cookie> {
    let list: Vec<&str> = line.split('\t').collect();
    if list.len() != FIELDS {
        return None;
    }
    let s = |i: usize| list[i].to_string();
    Some(Cookie {
        domain: s(0),
        path: s(1),
        name: s(2),
        value: s(3),
        expires: list[4].parse().ok(),
        secure: list[5] == "1",
        http_only: list[6] == "1",
        version: list[7].parse().ok()?,
        same_site: s(8),
        created: list[9].parse().ok()?,
        comment: s(10),
    })
}

#[derive(Default)]
pub struct CookieVars(OnceLock<Cookie>);

#[derive(Default)]
pub struct StoreVars(OnceLock<Arc<Jar>>);

pub unsafe fn new_cookie(cookie: Cookie) -> Id {
    let o = create(class("NSHTTPCookie"));
    ivars::<CookieVars>(o).0.set(cookie).ok();
    objc_autorelease(o)
}

pub unsafe fn cookie_of(o: Id) -> &'static Cookie {
    ivars::<CookieVars>(o).0.get_or_init(Cookie::default)
}

pub fn new_store(j: Arc<Jar>) -> Id {
    unsafe {
        let o = create(class("NSHTTPCookieStorage"));
        ivars::<StoreVars>(o).0.set(j).ok();
        o
    }
}

pub unsafe fn jar(o: Id) -> &'static Arc<Jar> {
    ivars::<StoreVars>(o).0.get_or_init(Default::default)
}

fn shared_file() -> PathBuf {
    data_dir()
        .join("cookies")
        .join(super::program_id().replace('/', "_"))
}

pub fn shared() -> Id {
    static S: OnceLock<Id> = OnceLock::new();
    *S.get_or_init(|| new_store(Arc::new(Jar::open(shared_file()))))
}

pub fn shared_jar() -> Arc<Jar> {
    static PLAIN: OnceLock<Arc<Jar>> = OnceLock::new();
    if crate::mac::objc::class_named("NSHTTPCookieStorage").is_some() {
        unsafe { jar(shared()).clone() }
    } else {
        PLAIN
            .get_or_init(|| Arc::new(Jar::open(shared_file())))
            .clone()
    }
}

unsafe fn changed(object: Id) {
    let c = msg!(class("NSNotificationCenter"), "defaultCenter", () -> Id);
    msg!(
        c,
        "postNotificationName:object:",
        (Id, Id) -> (),
        cfstr("NSHTTPCookieManagerCookiesChangedNotification"),
        object
    );
}

pub unsafe fn array(l: impl IntoIterator<Item = Id>) -> Id {
    let object = msg!(class("NSMutableArray"), "array", () -> Id);
    for o in l {
        msg!(object, "addObject:", (Id) -> (), o);
    }
    object
}

pub unsafe fn items(object: Id) -> Vec<Id> {
    (0..msg!(object, "count", () -> usize))
        .map(|i| msg!(object, "objectAtIndex:", (usize) -> Id, i))
        .collect()
}

pub unsafe fn dict(l: impl IntoIterator<Item = (Id, Id)>) -> Id {
    let object = msg!(class("NSMutableDictionary"), "dictionary", () -> Id);
    for (k, v) in l {
        if v != 0 {
            msg!(object, "setObject:forKey:", (Id, Id) -> (), v, k);
        }
    }
    object
}

pub unsafe fn url_text(u: Id) -> String {
    text(msg!(u, "absoluteString", () -> Id))
}

unsafe fn when(s: f64) -> Id {
    msg!(
        class("NSDate"),
        "dateWithTimeIntervalSince1970:",
        (f64) -> Id,
        s
    )
}

unsafe fn loose(object: Id) -> String {
    if object == 0 {
        String::new()
    } else if is_kind(object, "NSString") {
        text(object)
    } else if responds(object, "stringValue") {
        text(msg!(object, "stringValue", () -> Id))
    } else {
        text(msg!(object, "description", () -> Id))
    }
}

unsafe fn from_properties(object: Id) -> Option<Cookie> {
    let raw = |k: &str| msg!(object, "objectForKey:", (Id) -> Id, cfstr(k));
    let get = |k: &str| loose(raw(k));
    let flag = |k: &str| {
        let v = get(k);
        !v.is_empty() && !["0", "no", "false"].contains(&v.to_ascii_lowercase().as_str())
    };
    let origin = raw("OriginURL");
    let origin = if origin == 0 {
        String::new()
    } else if is_kind(origin, "NSURL") {
        url_text(origin)
    } else {
        text(origin)
    };
    let mut cookie = Cookie {
        name: get("Name"),
        value: get("Value"),
        domain: get("Domain").to_ascii_lowercase(),
        path: get("Path"),
        secure: flag("Secure"),
        http_only: flag("HttpOnly"),
        version: get("Version").parse().unwrap_or(0),
        same_site: get("SameSite"),
        created: now(),
        comment: get("Comment"),
        expires: None,
    };
    if cookie.domain.is_empty() {
        cookie.domain = split_url(&origin).1;
    }
    if cookie.path.is_empty() && !origin.is_empty() {
        cookie.path = "/".into();
    }
    if cookie.name.is_empty()
        || raw("Value") == 0
        || cookie.domain.is_empty()
        || cookie.path.is_empty()
    {
        return None;
    }
    let e = raw("Expires");
    if e != 0 {
        cookie.expires = if is_kind(e, "NSDate") {
            Some(msg!(e, "timeIntervalSince1970", () -> f64) as i64)
        } else {
            date(&loose(e))
        };
    }
    if let Ok(a) = get("Max-Age").parse::<i64>() {
        cookie.expires = Some(cookie.created + a);
    }
    if flag("Discard") {
        cookie.expires = None;
    }
    Some(cookie)
}

pub fn constants(map: &mut HashMap<&'static str, usize>) {
    string_constants(
        map,
        "NSHTTPCookieName=Name NSHTTPCookieValue=Value NSHTTPCookieOriginURL=OriginURL \
         NSHTTPCookieVersion=Version NSHTTPCookieDomain=Domain NSHTTPCookiePath=Path \
         NSHTTPCookieSecure=Secure NSHTTPCookieExpires=Expires NSHTTPCookieComment=Comment \
         NSHTTPCookieCommentURL=CommentURL NSHTTPCookieDiscard=Discard \
         NSHTTPCookieMaximumAge=Max-Age NSHTTPCookiePort=Port NSHTTPCookieSameSitePolicy=SameSite \
         NSHTTPCookieSameSiteLax=lax NSHTTPCookieSameSiteStrict=strict \
         NSHTTPCookieManagerCookiesChangedNotification \
         NSHTTPCookieManagerAcceptPolicyChangedNotification",
    );
}

crate::classes! {
    class NSHTTPCookie: NSObject [CookieVars] {
        + "cookieWithProperties:" "@@:@"
        fn(me: Id, s: Sel, p: Id) -> Id {
            from_properties(p).map_or(0, |c| new_cookie(c))
        }

        + "cookiesWithResponseHeaderFields:forURL:" "@@:@@"
        fn(me: Id, s: Sel, h: Id, u: Id) -> Id {
            let url = url_text(u);
            let keys = msg!(h, "allKeys", () -> Id);
            let mut list = vec![];
            for k in items(keys) {
                if text(k).eq_ignore_ascii_case("set-cookie") {
                    list.extend(
                        split_joined(&text(msg!(h, "objectForKey:", (Id) -> Id, k)))
                            .into_iter()
                            .filter_map(|c| parse(c, &url))
                            .map(|c| new_cookie(c)),
                    );
                }
            }
            array(list)
        }

        + "requestHeaderFieldsWithCookies:" "@@:@"
        fn(me: Id, s: Sel, l: Id) -> Id {
            let cookies: Vec<Cookie> = items(l).into_iter().map(|c| cookie_of(c).clone()).collect();
            if cookies.is_empty() {
                return dict([]);
            }
            dict([(cfstr("Cookie"), string(&header(&cookies)))])
        }

        - "initWithProperties:" "@@:@"
        fn(me: Id, s: Sel, p: Id) -> Id {
            match from_properties(p) {
                Some(cookie) => {
                    ivars::<CookieVars>(me).0.set(cookie).ok();
                    me
                }
                None => {
                    objc_release(me);
                    0
                }
            }
        }

        - "properties" "@@:"
        fn(me: Id, s: Sel) -> Id {
            let cookie = cookie_of(me);
            let t = |s: &str| if s.is_empty() { 0 } else { string(s) };
            let mut list = vec![
                ("Name", string(&cookie.name)),
                ("Value", string(&cookie.value)),
                ("Domain", string(&cookie.domain)),
                ("Path", string(&cookie.path)),
                ("Version", string(&cookie.version.to_string())),
                ("Secure", if cookie.secure { string("TRUE") } else { 0 }),
                ("HttpOnly", if cookie.http_only { string("TRUE") } else { 0 }),
                ("SameSite", t(&cookie.same_site)),
                ("Comment", t(&cookie.comment)),
            ];
            list.push(match cookie.expires {
                Some(e) => ("Expires", when(e as f64)),
                None => ("Discard", string("TRUE")),
            });
            dict(list.into_iter().map(|(k, v)| (cfstr(k), v)))
        }

        - "name" "@@:"
        fn(me: Id, s: Sel) -> Id {
            string(&cookie_of(me).name)
        }

        - "value" "@@:"
        fn(me: Id, s: Sel) -> Id {
            string(&cookie_of(me).value)
        }

        - "domain" "@@:"
        fn(me: Id, s: Sel) -> Id {
            string(&cookie_of(me).domain)
        }

        - "path" "@@:"
        fn(me: Id, s: Sel) -> Id {
            string(&cookie_of(me).path)
        }

        - "expiresDate" "@@:"
        fn(me: Id, s: Sel) -> Id {
            cookie_of(me).expires.map_or(0, |e| when(e as f64))
        }

        - "isSessionOnly" "B@:"
        fn(me: Id, s: Sel) -> bool {
            cookie_of(me).expires.is_none()
        }

        - "isSecure" "B@:"
        fn(me: Id, s: Sel) -> bool {
            cookie_of(me).secure
        }

        - "isHTTPOnly" "B@:"
        fn(me: Id, s: Sel) -> bool {
            cookie_of(me).http_only
        }

        - "version" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            cookie_of(me).version as usize
        }

        - "sameSitePolicy" "@@:"
        fn(me: Id, s: Sel) -> Id {
            match cookie_of(me).same_site.as_str() {
                "" | "none" => 0,
                p => string(p),
            }
        }

        - "comment" "@@:"
        fn(me: Id, s: Sel) -> Id {
            let comment = &cookie_of(me).comment;
            if comment.is_empty() {
                0
            } else {
                string(comment)
            }
        }

        - "commentURL" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "portList" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "copyWithZone:" "@@:^v"
        fn(me: Id, s: Sel, z: usize) -> Id {
            objc_retain(me)
        }

        - "isEqual:" "B@:@"
        fn(me: Id, s: Sel, o: Id) -> bool {
            me == o
                || is_kind(o, "NSHTTPCookie") && cookie_of(me).same(cookie_of(o)) && cookie_of(me).value == cookie_of(o).value
        }

        - "hash" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            cookie_of(me)
                .name
                .bytes()
                .fold(5381, |h: usize, b| h.wrapping_mul(33) ^ b as usize)
        }

        - "description" "@@:"
        fn(me: Id, s: Sel) -> Id {
            let cookie = cookie_of(me);
            string(&format!(
                "<NSHTTPCookie name:\"{}\" domain:\"{}\" path:\"{}\" value: hidden>",
                cookie.name, cookie.domain, cookie.path
            ))
        }
    }

    class NSHTTPCookieStorage: NSObject [StoreVars] {
        + "sharedHTTPCookieStorage" "@@:"
        fn(me: Id, s: Sel) -> Id {
            shared()
        }

        + "sharedCookieStorageForGroupContainerIdentifier:" "@@:@"
        fn(me: Id, s: Sel, g: Id) -> Id {
            shared()
        }

        - "cookies" "@@:"
        fn(me: Id, s: Sel) -> Id {
            array(jar(me).all().into_iter().map(|c| new_cookie(c)))
        }

        - "cookiesForURL:" "@@:@"
        fn(me: Id, s: Sel, u: Id) -> Id {
            if u == 0 {
                return array([]);
            }
            array(
                jar(me)
                    .matching(&url_text(u))
                    .into_iter()
                    .map(|c| new_cookie(c)),
            )
        }

        - "setCookie:" "v@:@"
        fn(me: Id, s: Sel, c: Id) {
            if c != 0 {
                jar(me).set(vec![cookie_of(c).clone()]);
                changed(me);
            }
        }

        - "deleteCookie:" "v@:@"
        fn(me: Id, s: Sel, c: Id) {
            if c != 0 {
                jar(me).remove(|o| o.same(cookie_of(c)));
                changed(me);
            }
        }

        - "setCookies:forURL:mainDocumentURL:" "v@:@@@"
        fn(me: Id, s: Sel, l: Id, u: Id, m: Id) {
            let j = jar(me);
            if j.policy.load(crate::order::Relaxed) == 2 && m != 0 {
                let (a, b) = (split_url(&url_text(u)).1, split_url(&url_text(m)).1);
                if !site(&a, &b) {
                    return;
                }
            }
            j.set(items(l).into_iter().map(|c| cookie_of(c).clone()).collect());
            changed(me);
        }

        - "removeCookiesSinceDate:" "v@:@"
        fn(me: Id, s: Sel, d: Id) {
            let t = msg!(d, "timeIntervalSince1970", () -> f64) as i64;
            jar(me).remove(|c| c.created >= t);
            changed(me);
        }

        - "sortedCookiesUsingDescriptors:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            let a = msg!(me, "cookies", () -> Id);
            msg!(a, "sortedArrayUsingDescriptors:", (Id) -> Id, d)
        }

        - "cookieAcceptPolicy" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            jar(me).policy.load(crate::order::Relaxed) as usize
        }

        - "setCookieAcceptPolicy:" "v@:Q"
        fn(me: Id, s: Sel, p: usize) {
            jar(me)
                .policy
                .store(p as u32, crate::order::Relaxed);
        }
    }
}

fn site(a: &str, b: &str) -> bool {
    let l = |h: &str| h.rsplit('.').take(2).map(String::from).collect::<Vec<_>>();
    l(a) == l(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        for d in [
            "Wed, 21 Oct 2015 07:28:00 GMT",
            "Wed, 21-Oct-2015 07:28:00 GMT",
            "Wednesday, 21-Oct-15 07:28:00 GMT",
            "Wed Oct 21 07:28:00 2015",
        ] {
            assert_eq!(date(d), Some(1445412480), "{d}");
        }
        assert_eq!(date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(date("Thu, 29 Feb 2024 23:59:59 GMT"), Some(1709251199));
        assert_eq!(date("nonsense"), None);
    }

    #[test]
    fn joined() {
        assert_eq!(
            split_joined("a=1; Expires=Wed, 21 Oct 2015 07:28:00 GMT; Path=/, b=2, c=x,y"),
            [
                "a=1; Expires=Wed, 21 Oct 2015 07:28:00 GMT; Path=/",
                "b=2",
                "c=x,y"
            ]
        );
    }

    #[test]
    fn rules() {
        let c = parse(
            "s=1; Domain=roblox.com; Path=/; Secure; HttpOnly; Max-Age=100",
            "https://www.roblox.com/a/b",
        )
        .unwrap();
        assert!(c.domain == ".roblox.com" && c.secure && c.http_only && c.expires.is_some());
        assert!(
            c.fits("https://roblox.com/")
                && c.fits("https://auth.roblox.com/x?y")
                && !c.fits("http://roblox.com/")
                && !c.fits("https://notroblox.com/")
                && !c.fits("https://roblox.com.evil.org/")
        );
        assert!(
            parse("s=1; Domain=com", "https://a.com/").is_none()
                && parse("s=1; Domain=b.com", "https://a.com/").is_none()
                && parse("novalue", "https://a.com/").is_none()
        );
        let p = parse("s=1", "https://a.com/x/y").unwrap();
        assert!(
            p.path == "/x"
                && p.domain == "a.com"
                && p.fits("https://a.com/x/z")
                && !p.fits("https://a.com/xy")
                && !p.fits("https://w.a.com/x/z")
                && p.expires.is_none()
        );
        assert_eq!(
            split_url("HTTPS://u:p@[::1]:80/a?b#c"),
            ("https".into(), "::1".into(), "/a".into())
        );
        assert_eq!(
            split_url("http://H.org?x"),
            ("http".into(), "h.org".into(), "/".into())
        );
    }

    #[test]
    fn file() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("yx-cookies-{}", std::process::id()));
        let f = d.join("a/jar");
        let j = Jar::open(f.clone());
        let u = "https://a.com/";
        j.set(vec![
            parse("keep=me; Max-Age=1000", u).unwrap(),
            parse("gone=x", u).unwrap(),
        ]);
        assert_eq!(
            std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::metadata(f.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        let k = Jar::open(f.clone());
        assert_eq!(header(&k.all()), "keep=me");
        k.set(vec![parse("keep=; Max-Age=0", u).unwrap()]);
        assert!(k.all().is_empty() && Jar::open(f).all().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}

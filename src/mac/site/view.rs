use std::cell::{RefCell, RefMut};
use std::sync::Arc;

use super::address::ME;
use super::block::{column, is_inside, rect, Action, Block, Button, Deed, Painter, Scaled, TOP};
use super::picture::{self, Picture};
use super::service::Service;
use super::{loaders, Answer, Found, Where};
use crate::mac::appkit::{app, desk};
use crate::mac::dispatch::on_main;
use crate::mac::graphics::pen::{Pen, BACK, LINE};
use crate::mac::graphics::{cg, Point, Rect};
use crate::mac::misc::web;
use crate::mac::objc::*;
use crate::msg;
use crate::words::say;

const WHEEL_STEP: f64 = 70.0;
const RESIZES_WITH_PARENT: usize = 2 | 16;
const WATCH_MOUSE: usize = 1 | 2 | 0x80 | 0x200;

mod key {
    pub const RETURN: u16 = 36;
    pub const TAB: u16 = 48;
    pub const BACKSPACE: u16 = 51;
    pub const ESCAPE: u16 = 53;
    pub const HOME: u16 = 115;
    pub const PAGE_UP: u16 = 116;
    pub const END: u16 = 119;
    pub const PAGE_DOWN: u16 = 121;
    pub const DOWN: u16 = 125;
    pub const UP: u16 = 126;
}

enum Part {
    Waiting,
    Failed(String),
    Ready(Found),
}

#[derive(Default)]
struct Page {
    now: Option<Where>,
    before: Vec<(Where, f64)>,
    parts: Vec<Part>,
    service: Option<Arc<Service>>,
    round: usize,
    note: Option<String>,
    sure: Option<Deed>,
    scaled: Scaled,
    spots: Vec<(Rect, Action)>,
    scroll: f64,
    high: f64,
    mouse: Option<(f64, f64)>,
    pressed: Option<Action>,
    focus: usize,
    signing: bool,
}

#[derive(Default)]
pub struct View(RefCell<Page>);

fn tidy(mut found: Found) -> Found {
    for block in &mut found.blocks {
        block.tidy();
    }
    found
}

fn joined(blocks: &mut Vec<Block>, more: Vec<Block>) {
    for block in more {
        match (blocks.last_mut(), block) {
            (Some(Block::Grid(kind, tiles)), Block::Grid(other, new)) if *kind == other => {
                tiles.extend(new);
            }
            (_, block) => blocks.push(block),
        }
    }
}

impl Page {
    fn spot(&self, at: (f64, f64)) -> Option<Action> {
        let mut found = self.spots.iter().rev();
        let found = found.find(|(place, _)| is_inside(*place, at));
        found.map(|(_, action)| action.clone())
    }

    fn scroll_by(&mut self, step: f64, height: f64) {
        let most = (self.high - height).max(0.0);
        self.scroll = (self.scroll + step).clamp(0.0, most);
    }

    fn draw(&mut self, pen: &mut Pen, width: f64, height: f64) -> Vec<Picture> {
        pen.fill(rect(0.0, 0.0, width, height), 0.0, BACK);
        let (left, wide) = column(width);
        let whole = pen.state.clip.clone();
        let signed_in = self
            .service
            .as_ref()
            .is_some_and(|service| service.signed_in());
        let mut painter = Painter {
            pen,
            scaled: &mut self.scaled,
            mouse: self.mouse.filter(|at| at.1 >= TOP),
            pressed: self.pressed.clone(),
            sure: self.sure.clone(),
            left,
            wide,
            high: height,
            y: TOP + 6.0 - self.scroll,
            focus: self.focus,
            spots: vec![],
            missing: vec![],
        };
        painter.clip_below_the_top();
        if let Some(note) = &self.note {
            painter.block(&Block::Note(note.clone()));
        }
        let mut is_waiting = false;
        let is_needed = !self.now.as_ref().is_some_and(Where::has_extras);
        for (index, part) in self.parts.iter().enumerate() {
            match part {
                Part::Waiting => is_waiting = true,
                Part::Failed(reason) if index == 0 || is_needed => {
                    painter.block(&Block::Note(reason.clone()));
                }
                Part::Failed(_) => {}
                Part::Ready(found) => {
                    for block in &found.blocks {
                        painter.block(block);
                    }
                    if found.next.is_some() {
                        painter.more(index);
                    }
                }
            }
        }
        if is_waiting {
            painter.block(&Block::Note(say!("Looking…")));
        }
        self.high = painter.y + self.scroll + 12.0;
        for (place, _) in &mut painter.spots {
            let hidden = (TOP - place.y).clamp(0.0, place.h);
            place.y += hidden;
            place.h -= hidden;
        }
        painter.pen.state.clip = whole;
        painter.mouse = self.mouse;
        let mut right = left + wide;
        for button in [Button::quiet(say!("Look again"), Action::Again)] {
            let button_width = painter.button_width(&button);
            right -= button_width;
            painter.button(rect(right, 14.0, button_width, 34.0), &button);
            right -= 8.0;
        }
        let mut nav = vec![];
        if !self.before.is_empty() {
            nav.push(Button::quiet(say!("Back"), Action::Back));
        }
        nav.push(Button::quiet(
            say!("Home"),
            Action::Go(Where::Home(String::new())),
        ));
        nav.push(Button::quiet(
            say!("Catalog"),
            Action::Go(Where::Catalog {
                category: "All".into(),
                word: String::new(),
            }),
        ));
        nav.push(Button::quiet(
            say!("Search"),
            Action::Go(Where::Find(String::new())),
        ));
        if signed_in {
            nav.push(Button::quiet(
                say!("Profile"),
                Action::Go(Where::Profile(ME)),
            ));
        } else {
            nav.push(Button::quiet(say!("Sign in"), Action::Go(Where::Login)));
        }
        let mut x = left;
        for button in nav {
            let button_width = painter.button_width(&button);
            if x + button_width > right {
                break;
            }
            painter.button(rect(x, 14.0, button_width, 34.0), &button);
            x += button_width + 8.0;
        }
        if self.scroll > 0.0 {
            painter
                .pen
                .fill(rect(0.0, TOP - 1.0, width, 1.0), 0.0, LINE);
        }
        let (spots, missing) = (painter.spots, painter.missing);
        self.spots = spots;
        let far = self.high - height;
        if far > 0.0 {
            let long = (height - TOP) * (height / self.high);
            let y = TOP + (height - TOP - long) * (self.scroll / far);
            pen.fill(rect(width - 7.0, y, 4.0, long), 2.0, LINE);
        }
        missing
    }
}

unsafe fn page(me: Id) -> RefMut<'static, Page> {
    let view: &'static View = &*(ivars::<View>(me) as *const View);
    view.0.borrow_mut()
}

unsafe fn redraw(me: Id) {
    msg!(me, "setNeedsDisplay:", (i32) -> (), 1);
}

unsafe fn size(me: Id) -> (f64, f64) {
    let bounds = msg!(me, "bounds", () -> Rect);
    (bounds.w, bounds.h)
}

fn later(me: Id, round: usize, change: impl FnOnce(&mut Page) + Send + 'static) {
    on_main(move || unsafe {
        if page(me).round == round {
            change(&mut page(me));
            redraw(me);
        }
        objc_release(me);
    });
}

unsafe fn look(me: Id) {
    let cookies = web::cookies_around(me);
    let (now, round, service) = {
        let mut page = page(me);
        let Some(now) = page.now.clone() else { return };
        let service = Arc::new(Service::new(cookies));
        page.round += 1;
        page.parts = loaders(&now).iter().map(|_| Part::Waiting).collect();
        page.service = Some(service.clone());
        page.sure = None;
        page.signing = false;
        (now, page.round, service)
    };
    redraw(me);
    for (index, loader) in loaders(&now).iter().enumerate() {
        objc_retain(me);
        let (now, service) = (now.clone(), service.clone());
        std::thread::spawn(move || {
            let part = match loader(&now, &service, "") {
                Ok(found) => Part::Ready(tidy(found)),
                Err(reason) => Part::Failed(reason),
            };
            later(me, round, move |page| page.parts[index] = part);
        });
    }
}

unsafe fn go(me: Id, to: Where, scroll: f64) {
    {
        let mut page = page(me);
        page.now = Some(to);
        page.scroll = scroll;
        page.note = None;
        page.focus = 0;
        page.signing = false;
        page.scaled.clear();
    }
    look(me);
}

unsafe fn load_more(me: Id, index: usize) {
    let (now, round, service, cursor) = {
        let mut page = page(me);
        let Some(Part::Ready(found)) = page.parts.get_mut(index) else {
            return;
        };
        let Some(cursor) = found.next.take() else {
            return;
        };
        let (Some(now), Some(service)) = (page.now.clone(), page.service.clone()) else {
            return;
        };
        (now, page.round, service, cursor)
    };
    redraw(me);
    objc_retain(me);
    std::thread::spawn(move || {
        let loader = loaders(&now)[index];
        let answer: Answer = loader(&now, &service, &cursor).map(tidy);
        later(me, round, move |page| match answer {
            Ok(more) => {
                if let Some(Part::Ready(found)) = page.parts.get_mut(index) {
                    joined(&mut found.blocks, more.blocks);
                    found.next = more.next;
                }
            }
            Err(reason) => page.note = Some(reason),
        });
    });
}

fn carry_out(service: &Service, deed: &Deed) -> Result<(), String> {
    let friends = |path: String| service.post("friends", &path, "{}");
    match deed {
        Deed::Befriend(id) => {
            let body = "{\"friendshipOriginSourceType\":\"UserProfile\"}";
            service.post(
                "friends",
                &format!("/v1/users/{id}/request-friendship"),
                body,
            )
        }
        Deed::Unfriend(id) => friends(format!("/v1/users/{id}/unfriend")),
        Deed::Accept(id) => friends(format!("/v1/users/{id}/accept-friend-request")),
        Deed::Decline(id) => friends(format!("/v1/users/{id}/decline-friend-request")),
        Deed::Follow(id) => friends(format!("/v1/users/{id}/follow")),
        Deed::Unfollow(id) => friends(format!("/v1/users/{id}/unfollow")),
        Deed::JoinGroup(id) => service.post("groups", &format!("/v1/groups/{id}/users"), "{}"),
        Deed::LeaveGroup(id) => {
            let me = service.me()?;
            service.delete("groups", &format!("/v1/groups/{id}/users/{me}"))
        }
    }
    .map(|_| ())
}

unsafe fn make_private_server(me: Id, universe: u64) {
    let (round, service) = {
        let mut page = page(me);
        let Some(service) = page.service.clone() else {
            return;
        };
        page.note = Some(say!("Making your private server..."));
        (page.round, service)
    };
    redraw(me);
    objc_retain(me);
    std::thread::spawn(move || {
        let result = crate::mac::net::games::make_private_server(&service, universe, "My server");
        on_main(move || {
            if page(me).round == round {
                page(me).note = result.err();
                look(me);
            }
            objc_release(me);
        });
    });
}

unsafe fn perform(me: Id, deed: Deed) {
    let (round, service) = {
        let mut page = page(me);
        if deed.asks_twice() && page.sure.as_ref() != Some(&deed) {
            page.sure = Some(deed);
            return;
        }
        page.sure = None;
        let Some(service) = page.service.clone() else {
            return;
        };
        (page.round, service)
    };
    objc_retain(me);
    std::thread::spawn(move || {
        let result = carry_out(&service, &deed);
        on_main(move || {
            if page(me).round == round {
                page(me).note = result.err();
                look(me);
            }
            objc_release(me);
        });
    });
}

unsafe fn activate(me: Id, action: Action) {
    if !matches!(action, Action::Do(_)) {
        page(me).sure = None;
    }
    match action {
        Action::Go(to) => {
            let scroll = {
                let mut page = page(me);
                if let Some(now) = page.now.clone().filter(|now| *now != to) {
                    let scroll = page.scroll;
                    page.before.push((now, scroll));
                }
                0.0
            };
            go(me, to, scroll);
        }
        Action::Back => {
            let before = page(me).before.pop();
            if let Some((to, scroll)) = before {
                go(me, to, scroll);
            }
        }
        Action::Again => {
            page(me).note = None;
            look(me);
        }
        Action::Browser(address) => {
            desk::open(&address);
        }
        Action::Join(link) => {
            eprintln!("yx: joining from a page");
            on_main(move || app::again(&link, ""));
        }
        Action::More(index) => load_more(me, index),
        Action::Do(deed) => perform(me, deed),
        Action::Focus(slot) => page(me).focus = slot,
        Action::SignIn => {
            sign_in(me);
            return;
        }
        Action::SignOut => {
            if let Some(service) = page(me).service.clone() {
                service.sign_out();
            }
            web::forget_cookies_around(me);
            go(me, Where::Login, 0.0);
        }
        Action::MakePrivateServer(universe) => {
            make_private_server(me, universe);
            return;
        }
    }
    redraw(me);
}

pub unsafe fn show(parent: Id, to: Where) -> Id {
    let view = objc_autorelease(msg!(
        msg!(class("__YXPage"), "alloc", () -> Id),
        "initWithFrame:",
        (Rect) -> Id,
        msg!(parent, "bounds", () -> Rect)
    ));
    msg!(view, "setAutoresizingMask:", (usize) -> (), RESIZES_WITH_PARENT);
    let area = objc_autorelease(msg!(
        msg!(class("NSTrackingArea"), "alloc", () -> Id),
        "initWithRect:options:owner:userInfo:",
        (Rect, usize, Id, Id) -> Id,
        msg!(view, "bounds", () -> Rect),
        WATCH_MOUSE,
        view,
        0
    ));
    msg!(view, "addTrackingArea:", (Id) -> (), area);
    msg!(parent, "addSubview:", (Id) -> (), view);
    go(view, to, 0.0);
    view
}

unsafe fn mouse(me: Id, event: Id) -> (f64, f64) {
    let at = msg!(event, "locationInWindow", () -> Point);
    let at = msg!(me, "convertPoint:fromView:", (Point, Id) -> Point, at, 0);
    (at.x, at.y)
}

unsafe fn hover(me: Id, at: Option<(f64, f64)>) -> Option<Action> {
    let (before, now) = {
        let mut page = page(me);
        let before = page.mouse.and_then(|at| page.spot(at));
        page.mouse = at;
        (before, at.and_then(|at| page.spot(at)))
    };
    if before != now {
        let cursors = class("NSCursor");
        let cursor = if now.is_some() {
            msg!(cursors, "pointingHandCursor", () -> Id)
        } else {
            msg!(cursors, "arrowCursor", () -> Id)
        };
        msg!(cursor, "set", () -> ());
        redraw(me);
    }
    now
}

unsafe fn scroll(me: Id, step: f64) {
    let height = size(me).1;
    page(me).scroll_by(step, height);
    redraw(me);
}

unsafe fn field_text(page: &Page, slot: usize) -> String {
    for part in &page.parts {
        if let Part::Ready(found) = part {
            for block in &found.blocks {
                if let Block::Field(field) = block {
                    if field.slot == slot {
                        return field.text.clone();
                    }
                }
            }
        }
    }
    String::new()
}

enum Edit {
    Erase,
    Add(String),
}

fn edit_field(page: &mut Page, focus: usize, edit: &Edit) -> Option<String> {
    let mut updated = None;
    for part in &mut page.parts {
        if let Part::Ready(found) = part {
            for block in &mut found.blocks {
                if let Block::Field(field) = block {
                    if field.slot == focus {
                        match edit {
                            Edit::Erase => {
                                field.text.pop();
                            }
                            Edit::Add(text) => field.text.push_str(text),
                        }
                        updated = Some(field.text.clone());
                    }
                }
            }
        }
    }
    updated
}

unsafe fn sign_in(me: Id) {
    let (round, service, user, pass) = {
        let mut page = page(me);
        if page.signing {
            return;
        }
        let user = field_text(&page, 0);
        let pass = field_text(&page, 1);
        let Some(service) = page.service.clone() else {
            return;
        };
        if user.trim().is_empty() || pass.is_empty() {
            page.note = Some(say!("Type your username and password."));
            drop(page);
            redraw(me);
            return;
        }
        page.signing = true;
        page.note = Some(say!("Signing in…"));
        (page.round, service, user, pass)
    };
    redraw(me);
    objc_retain(me);
    std::thread::spawn(move || {
        let result = service.login(&user, &pass);
        on_main(move || unsafe {
            if page(me).round == round {
                page(me).signing = false;
                match result {
                    Ok(()) => {
                        page(me).note = None;
                        go(me, Where::Profile(ME), 0.0);
                    }
                    Err(reason) => {
                        page(me).note = Some(reason);
                        redraw(me);
                    }
                }
            }
            objc_release(me);
        });
    });
}

unsafe fn typed(me: Id, event: Id) -> bool {
    let (now, focus) = {
        let page = page(me);
        match &page.now {
            Some(now) => (now.clone(), page.focus),
            None => return false,
        }
    };
    let slots = match &now {
        Where::Login => 2,
        Where::Search(_) | Where::Find(_) | Where::Catalog { .. } => 1,
        _ => return false,
    };
    let edit = match msg!(event, "keyCode", () -> u16) {
        key::TAB if slots > 1 => {
            page(me).focus = (focus + 1) % slots;
            redraw(me);
            return true;
        }
        key::RETURN => {
            match &now {
                Where::Login => sign_in(me),
                _ => {
                    page(me).note = None;
                    look(me);
                }
            }
            return true;
        }
        key::BACKSPACE => Edit::Erase,
        _ => {
            let letters = text(msg!(event, "characters", () -> Id));
            let is_text = |c: char| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c);
            if letters.is_empty() || !letters.chars().all(is_text) {
                return false;
            }
            Edit::Add(letters)
        }
    };
    let updated = {
        let mut page = page(me);
        let updated = edit_field(&mut page, focus, &edit);
        if let Some(text) = &updated {
            match &mut page.now {
                Some(Where::Search(word)) => *word = text.clone(),
                Some(Where::Find(word)) => *word = text.clone(),
                Some(Where::Catalog { word, .. }) => *word = text.clone(),
                _ => {}
            }
        }
        updated
    };
    if updated.is_some() {
        redraw(me);
    }
    true
}

crate::classes! {
    class __YXPage: NSView [View] {
        - "isFlipped" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "isOpaque" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "acceptsFirstResponder" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "acceptsFirstMouse:" "c@:@"
        fn(me: Id, s: Sel, e: Id) -> bool {
            true
        }

        - "viewDidMoveToWindow" "v@:"
        fn(me: Id, s: Sel) {
            if msg!(me, "window", () -> Id) == 0 {
                page(me).round += 1;
                page(me).scaled.clear();
                picture::forget_all();
            }
        }

        - "drawRect:" "v@:{CGRect={CGPoint=dd}{CGSize=dd}}"
        fn(me: Id, s: Sel, r: Rect) {
            let context = crate::mac::appkit::view::target();
            let (width, height) = size(me);
            let mut missing = vec![];
            cg::with(context, |state, canvas| {
                let corner = state.matrix.apply(Point { x: 0.0, y: 0.0 });
                let mut pen = Pen::inside(canvas, state.clone(), state.matrix.scale(), corner);
                missing = page(me).draw(&mut pen, width, height);
            });
            let service = page(me).service.clone();
            if let Some(service) = service.filter(|_| !missing.is_empty()) {
                let round = page(me).round;
                let changed = move || {
                    objc_retain(me);
                    later(me, round, |_| {});
                };
                picture::want(&service, &missing, changed);
            }
        }

        - "mouseMoved:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            hover(me, Some(mouse(me, e)));
        }

        - "mouseDragged:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            hover(me, Some(mouse(me, e)));
        }

        - "mouseEntered:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            hover(me, Some(mouse(me, e)));
        }

        - "mouseExited:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            hover(me, None);
        }

        - "mouseDown:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            let spot = hover(me, Some(mouse(me, e)));
            page(me).pressed = spot;
            redraw(me);
        }

        - "mouseUp:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            let spot = hover(me, Some(mouse(me, e)));
            let pressed = page(me).pressed.take();
            redraw(me);
            if let Some(action) = spot.filter(|spot| Some(spot) == pressed.as_ref()) {
                activate(me, action);
            }
        }

        - "scrollWheel:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            let step = msg!(e, "scrollingDeltaY", () -> f64);
            let precise = msg!(e, "hasPreciseScrollingDeltas", () -> i8) != 0;
            scroll(me, if precise { -step } else { -step * WHEEL_STEP });
        }

        - "keyDown:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            let page_step = size(me).1 - TOP;
            match msg!(e, "keyCode", () -> u16) {
                key::ESCAPE => web::close_around(me),
                key::UP => scroll(me, -WHEEL_STEP),
                key::DOWN => scroll(me, WHEEL_STEP),
                key::PAGE_UP => scroll(me, -page_step),
                key::PAGE_DOWN => scroll(me, page_step),
                key::HOME => scroll(me, f64::MIN),
                key::END => scroll(me, f64::MAX),
                _ if typed(me, e) => {}
                key::BACKSPACE => activate(me, Action::Back),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::block::Tiles;
    use super::*;

    #[test]
    fn the_topmost_spot_wins() {
        let page = Page {
            spots: vec![
                (rect(0.0, 0.0, 100.0, 50.0), Action::Again),
                (rect(60.0, 10.0, 30.0, 30.0), Action::Back),
            ],
            ..Page::default()
        };
        assert!(page.spot((10.0, 10.0)) == Some(Action::Again));
        assert!(page.spot((70.0, 20.0)) == Some(Action::Back));
        assert!(page.spot((170.0, 20.0)).is_none());
    }

    #[test]
    fn more_tiles_go_into_the_same_grid() {
        let grid = || Block::Grid(Tiles::Games, vec![]);
        let mut blocks = vec![Block::Note("a".into()), grid()];
        joined(&mut blocks, vec![grid(), Block::Note("b".into())]);
        assert_eq!(blocks.len(), 3);
    }
}

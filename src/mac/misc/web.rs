use crate::order::Relaxed;
use std::sync::atomic::AtomicUsize;
use std::sync::OnceLock;

use super::*;
use crate::mac::foundation::{array, error_with, items, mutable_array, url_text};
use crate::mac::graphics::{Rect, Size};
use crate::mac::net::cookies::{cookie_of, Cookie};
use crate::mac::site::{self, Where};
use crate::msg;

const WHY: &str = "yx has no web view yet, so this page cannot be shown inside the app.";
const SITE: &str = "https://www.roblox.com/";
const OPENED: [&str; 2] = [
    "This page is open in your browser",
    "yx has no web view yet. Carry on in the browser: pick a server there and press Join or Play, \
     and the game starts here.",
];

const CHECK: [&str; 2] = [
    "This page can't be shown here yet",
    "yx has no web view. Is this a security check while signing in? Then sign in at roblox.com in \
     your own browser and press Play on a game there.",
];

fn abroad(page: &str) -> bool {
    let path = page.split(['?', '#']).next().unwrap().to_lowercase();
    (path.starts_with("https://") || path.starts_with("http://"))
        && ![
            "captcha",
            "challenge",
            "arkose",
            "/login",
            "/signup",
            "two-step",
            "twostep",
            "verification",
        ]
        .iter()
        .any(|w| path.contains(w))
}

unsafe fn closer(me: Id) -> Id {
    let mut object = msg!(me, "superview", () -> Id);
    while object != 0 && !responds(object, "closeButtonAction:") {
        object = msg!(object, "superview", () -> Id);
    }
    object
}

unsafe fn listen(me: Id, ear: Id) {
    let w = msg!(me, "window", () -> Id);
    if w == 0 {
        return;
    }
    let now = msg!(w, "firstResponder", () -> Id);

    let now = if responds(now, "isFieldEditor") && msg!(now, "isFieldEditor", () -> i8) != 0 {
        msg!(now, "delegate", () -> Id)
    } else {
        now
    };
    let mine = now == w
        || now == me
        || responds(now, "isDescendantOf:") && msg!(now, "isDescendantOf:", (Id) -> i8, me) != 0;
    if ear != 0 {
        if !mine {
            set(me, "before", now);
        }
        msg!(w, "makeFirstResponder:", (Id) -> i8, ear);
    } else {
        let old = get(me, "before");
        if old != 0 && mine {
            msg!(w, "makeFirstResponder:", (Id) -> i8, old);
        }
        set(me, "before", 0);
    }
}

pub unsafe fn forget_cookies_around(view: Id) {
    let page = msg!(view, "superview", () -> Id);
    let configuration = msg!(page, "configuration", () -> Id);
    let store = msg!(configuration, "websiteDataStore", () -> Id);
    let store = msg!(store, "httpCookieStore", () -> Id);
    if get(store, "list") != 0 {
        msg!(get(store, "list"), "removeAllObjects", () -> ());
    }
}

pub unsafe fn cookies_around(view: Id) -> Vec<Cookie> {
    let page = msg!(view, "superview", () -> Id);
    let configuration = msg!(page, "configuration", () -> Id);
    let store = msg!(configuration, "websiteDataStore", () -> Id);
    let store = msg!(store, "httpCookieStore", () -> Id);
    items(cookies(store))
        .into_iter()
        .map(|cookie| cookie_of(cookie).clone())
        .collect()
}

pub unsafe fn close_around(view: Id) {
    close(msg!(view, "superview", () -> Id));
}

unsafe fn close(me: Id) {
    let object = closer(me);
    if object != 0 {
        msg!(object, "closeButtonAction:", (Id) -> (), me);
    }
}

pub unsafe fn finish(windows: &[Id]) {
    unsafe fn go(object: Id) {
        if msg!(object, "isKindOfClass:", (Class) -> i8, class("WKWebView")) != 0
            && (get(object, "sent") != 0 || get(object, "own") != 0)
        {
            return close(object);
        }
        for x in items(msg!(object, "subviews", () -> Id)) {
            go(x);
        }
    }
    for w in windows {
        let c = msg!(*w, "contentView", () -> Id);
        if c != 0 {
            go(c);
        }
    }
}

#[derive(Default)]
pub struct View {
    delegate: AtomicUsize,
    ui: AtomicUsize,
}

unsafe fn lazy(object: Id, key: &'static str, c: &str) -> Id {
    if get(object, key) == 0 {
        set(object, key, objc_autorelease(create(class(c))));
    }
    get(object, key)
}

unsafe fn cookies(object: Id) -> Id {
    if get(object, "list") == 0 {
        set(object, "list", mutable_array(&[]));
    }
    get(object, "list")
}

unsafe fn ask(object: Id, key: &str) -> Id {
    method(isa(object), sel(key)).map_or(0, |f| {
        std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel) -> Id>(f)(object, sel(key))
    })
}

unsafe fn forget(object: Id, c: Id) {
    for o in items(object) {
        if ["name", "domain", "path"]
            .iter()
            .all(|k| text(ask(o, k)) == text(ask(c, k)))
        {
            msg!(object, "removeObject:", (Id) -> (), o);
        }
    }
}

unsafe fn later(b: Id) {
    if b != 0 {
        let b = _Block_copy(b);
        on_main(move || {
            call_block!(b, () -> ());
            _Block_release(b);
        })
    }
}

unsafe fn explain(me: Id, page: &str) {
    set(me, "page", string(page));
    if get(me, "notice") != 0 {
        return;
    }
    let object = mutable_array(&[]);
    let [title, how] = if abroad(page) { OPENED } else { CHECK };
    let add = |o: Id| {
        msg!(object, "addObject:", (Id) -> (), o);
        msg!(me, "addSubview:", (Id) -> (), o);
    };
    let label = |text: &str| {
        let o = msg!(
            class("NSTextField"),
            "wrappingLabelWithString:",
            (Id) -> Id,
            string(text)
        );
        msg!(o, "setAlignment:", (isize) -> (), 1);
        o
    };
    let button = |text: &str, s: &str| {
        let o = msg!(
            class("NSButton"),
            "buttonWithTitle:target:action:",
            (Id, Id, Sel) -> Id,
            string(text),
            me,
            sel(s)
        );
        add(o);
        o
    };
    let t = label(title);
    msg!(
        t,
        "setFont:",
        (Id) -> (),
        msg!(class("NSFont"), "boldSystemFontOfSize:", (f64) -> Id, 16.0)
    );
    add(t);
    add(label(how));
    if abroad(page) {
        button("Open it again", "_yxOpen:");
    } else {
        button("Open roblox.com", "_yxSite:");
    }
    if closer(me) != 0 {
        button("Close", "_yxClose:");
    }
    set(me, "notice", object);
    place(me);
    msg!(me, "setNeedsDisplay:", (i32) -> (), 1);
}

unsafe fn place(me: Id) {
    const GAP: f64 = 12.0;
    let notice = get(me, "notice");
    if notice == 0 {
        return;
    }
    let bounds = msg!(me, "bounds", () -> Rect);
    let parts = items(notice);
    let sizes: Vec<Rect> = parts
        .iter()
        .map(|part| {
            if msg!(*part, "isKindOfClass:", (Class) -> i8, class("NSTextField")) != 0 {
                let width = (bounds.w - 40.0).clamp(80.0, 420.0);
                msg!(*part, "setPreferredMaxLayoutWidth:", (f64) -> (), width);
            }
            msg!(*part, "sizeToFit", () -> ());
            msg!(*part, "frame", () -> Rect)
        })
        .collect();
    let height = sizes.iter().map(|size| size.h + GAP).sum::<f64>() - GAP;
    let mut y = bounds.y + (bounds.h + height) / 2.0;
    for (part, size) in parts.iter().zip(&sizes) {
        y -= size.h;
        let frame = Rect {
            x: (bounds.x + (bounds.w - size.w) / 2.0).round(),
            y: y.round(),
            ..*size
        };
        msg!(*part, "setFrame:", (Rect) -> (), frame);
        y -= GAP;
    }
}

unsafe fn delegate(me: Id, q: &str) -> Id {
    let delegate = ivars::<View>(me).delegate.load(Relaxed);
    if delegate != 0 && responds(delegate, q) {
        delegate
    } else {
        0
    }
}

unsafe fn tell_loaded(me: Id) {
    let navigation = objc_autorelease(create(class("WKNavigation")));
    for q in [
        "webView:didStartProvisionalNavigation:",
        "webView:didCommitNavigation:",
        "webView:didFinishNavigation:",
    ] {
        let d = delegate(me, q);
        if d != 0 {
            std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel, Id, Id)>(
                method(isa(d), sel(q)).unwrap(),
            )(d, sel(q), me, navigation);
        }
    }
}

unsafe fn load(me: Id, page: String) -> Id {
    let Some(to) = Where::read(&page) else {
        return fail(me, page);
    };
    eprintln!("yx: the app wants a page that yx draws itself");
    objc_retain(me);
    on_main(move || {
        let before = get(me, "own");
        if before != 0 {
            msg!(before, "removeFromSuperview", () -> ());
        }
        let own = site::show(me, to);
        set(me, "own", own);
        listen(me, own);
        tell_loaded(me);
        objc_release(me);
    });
    objc_autorelease(create(class("WKNavigation")))
}

unsafe fn fail(me: Id, page: String) -> Id {
    once("the app wants to show a web page; there is no web view yet, so it opens in the browser");
    eprintln!("yx: web page: {}", page.split(['?', '#']).next().unwrap());
    let object = objc_autorelease(create(class("WKNavigation")));
    objc_retain(me);
    objc_retain(object);
    on_main(move || {
        explain(me, &page);
        let d = delegate(me, "webView:didStartProvisionalNavigation:");
        if d != 0 {
            msg!(
                d,
                "webView:didStartProvisionalNavigation:",
                (Id, Id) -> (),
                me,
                object
            );
        }
        let d = delegate(me, "webView:didFailProvisionalNavigation:withError:");
        if d != 0 {
            msg!(
                d,
                "webView:didFailProvisionalNavigation:withError:",
                (Id, Id, Id) -> (),
                me,
                object,
                error_with(
                    "WebKitErrorDomain",
                    101,
                    WHY,
                    &[("NSErrorFailingURLStringKey", string(&page))]
                )
            );
        }

        if isa(me) == class("WKWebView") {
            tell_loaded(me);
        }
        objc_release(object);
        objc_release(me);
    });
    object
}

crate::classes! {
    class WKNavigation: NSObject [()] {}

    class WKPreferences: NSObject [()] {
        - "setJavaScriptCanOpenWindowsAutomatically:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setJavaScriptEnabled:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setValue:forUndefinedKey:" "v@:@@"
        fn(me: Id, s: Sel, v: Id, k: Id) {}
    }

    class WebPreferences: NSObject [()] {
        - "setPlugInsEnabled:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setJavaScriptEnabled:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setJavaScriptCanOpenWindowsAutomatically:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        + "standardPreferences" "@@:"
        fn(me: Id, s: Sel) -> Id {
            static P: OnceLock<Id> = OnceLock::new();
            *P.get_or_init(|| create(class("WebPreferences")))
        }

        - "setValue:forUndefinedKey:" "v@:@@"
        fn(me: Id, s: Sel, v: Id, k: Id) {}
    }

    class WKUserContentController: NSObject [()] {
        - "addScriptMessageHandler:name:" "v@:@@"
        fn(me: Id, s: Sel, h: Id, n: Id) {}

        - "removeScriptMessageHandlerForName:" "v@:@"
        fn(me: Id, s: Sel, n: Id) {}

        - "addUserScript:" "v@:@"
        fn(me: Id, s: Sel, u: Id) {}

        - "removeAllUserScripts" "v@:"
        fn(me: Id, s: Sel) {}
    }

    class WKHTTPCookieStore: NSObject [Bag] {
        - "getAllCookies:" "v@:@?"
        fn(me: Id, s: Sel, b: Id) {
            let object = objc_retain(array(&items(cookies(me))));
            let b = _Block_copy(b);
            on_main(move || {
                call_block!(b, (Id) -> (), object);
                _Block_release(b);
                objc_release(object);
            })
        }

        - "setCookie:completionHandler:" "v@:@@?"
        fn(me: Id, s: Sel, c: Id, b: Id) {
            if c != 0 {
                let l = cookies(me);
                forget(l, c);
                msg!(l, "addObject:", (Id) -> (), c);
            }
            later(b)
        }

        - "deleteCookie:completionHandler:" "v@:@@?"
        fn(me: Id, s: Sel, c: Id, b: Id) {
            if c != 0 {
                forget(cookies(me), c);
            }
            later(b)
        }

        - "addObserver:" "v@:@"
        fn(me: Id, s: Sel, o: Id) {}

        - "removeObserver:" "v@:@"
        fn(me: Id, s: Sel, o: Id) {}
    }

    class WKWebsiteDataStore: NSObject [Bag] {
        + "defaultDataStore" "@@:"
        fn(me: Id, s: Sel) -> Id {
            static P: OnceLock<Id> = OnceLock::new();
            *P.get_or_init(|| create(class("WKWebsiteDataStore")))
        }

        + "nonPersistentDataStore" "@@:"
        fn(me: Id, s: Sel) -> Id {
            objc_autorelease(create(class("WKWebsiteDataStore")))
        }

        - "httpCookieStore" "@@:"
        fn(me: Id, s: Sel) -> Id {
            lazy(me, "cookies", "WKHTTPCookieStore")
        }
    }

    class WKWebViewConfiguration: NSObject [Bag] {
        - "preferences" "@@:"
        fn(me: Id, s: Sel) -> Id {
            lazy(me, "preferences", "WKPreferences")
        }

        - "setPreferences:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            set(me, "preferences", v)
        }

        - "userContentController" "@@:"
        fn(me: Id, s: Sel) -> Id {
            lazy(me, "content", "WKUserContentController")
        }

        - "setUserContentController:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            set(me, "content", v)
        }

        - "websiteDataStore" "@@:"
        fn(me: Id, s: Sel) -> Id {
            if get(me, "store") == 0 {
                set(
                    me,
                    "store",
                    msg!(class("WKWebsiteDataStore"), "defaultDataStore", () -> Id),
                );
            }
            get(me, "store")
        }

        - "setWebsiteDataStore:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            set(me, "store", v)
        }

        - "applicationNameForUserAgent" "@@:"
        fn(me: Id, s: Sel) -> Id {
            get(me, "name")
        }

        - "setApplicationNameForUserAgent:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            set(me, "name", v)
        }

        - "setMediaTypesRequiringUserActionForPlayback:" "v@:Q"
        fn(me: Id, s: Sel, v: usize) {}

        - "setValue:forUndefinedKey:" "v@:@@"
        fn(me: Id, s: Sel, v: Id, k: Id) {}

        - "copyWithZone:" "@@:^v"
        fn(me: Id, s: Sel, z: usize) -> Id {
            let n = create(class("WKWebViewConfiguration"));
            for k in ["preferences", "content", "store", "name"] {
                set(n, k, get(me, k));
            }
            n
        }
    }

    class __YXWebBase: NSView [Bag] {}

    class WKWebView: __YXWebBase [View] {
        - "initWithFrame:configuration:" "@@:{CGRect={CGPoint=dd}{CGSize=dd}}@"
        fn(me: Id, s: Sel, r: Rect, c: Id) -> Id {
            let me = msg!(me, "initWithFrame:", (Rect) -> Id, r);
            if me != 0 && c != 0 {
                set(me, "configuration", c);
            }
            me
        }

        - "configuration" "@@:"
        fn(me: Id, s: Sel) -> Id {
            lazy(me, "configuration", "WKWebViewConfiguration")
        }

        - "navigationDelegate" "@@:"
        fn(me: Id, s: Sel) -> Id {
            ivars::<View>(me).delegate.load(Relaxed)
        }

        - "setNavigationDelegate:" "v@:@"
        fn(me: Id, s: Sel, d: Id) {
            ivars::<View>(me).delegate.store(d, Relaxed)
        }

        - "UIDelegate" "@@:"
        fn(me: Id, s: Sel) -> Id {
            ivars::<View>(me).ui.load(Relaxed)
        }

        - "setUIDelegate:" "v@:@"
        fn(me: Id, s: Sel, d: Id) {
            ivars::<View>(me).ui.store(d, Relaxed)
        }

        - "loadRequest:" "@@:@"
        fn(me: Id, s: Sel, r: Id) -> Id {
            load(
                me,
                if r == 0 {
                    String::new()
                } else {
                    url_text(msg!(r, "URL", () -> Id))
                },
            )
        }

        - "loadHTMLString:baseURL:" "@@:@@"
        fn(me: Id, s: Sel, h: Id, u: Id) -> Id {
            fail(me, String::new())
        }

        - "evaluateJavaScript:completionHandler:" "v@:@@?"
        fn(me: Id, s: Sel, j: Id, b: Id) {
            if b == 0 {
                return;
            }
            let b = _Block_copy(b);
            on_main(move || {
                call_block!(
                    b,
                    (Id, Id) -> (),
                    0,
                    error_with("WKErrorDomain", 4, WHY, &[])
                );
                _Block_release(b);
            })
        }

        - "URL" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "title" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "isLoading" "c@:"
        fn(me: Id, s: Sel) -> i32 {
            0
        }

        - "canGoBack" "c@:"
        fn(me: Id, s: Sel) -> i32 {
            0
        }

        - "canGoForward" "c@:"
        fn(me: Id, s: Sel) -> i32 {
            0
        }

        - "estimatedProgress" "d@:"
        fn(me: Id, s: Sel) -> f64 {
            0.0
        }

        - "goBack" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "goForward" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "reload" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "stopLoading" "v@:"
        fn(me: Id, s: Sel) {}

        - "customUserAgent" "@@:"
        fn(me: Id, s: Sel) -> Id {
            get(me, "agent")
        }

        - "setCustomUserAgent:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            set(me, "agent", v)
        }

        - "valueForUndefinedKey:" "@@:@"
        fn(me: Id, s: Sel, k: Id) -> Id {
            0
        }

        - "setValue:forUndefinedKey:" "v@:@@"
        fn(me: Id, s: Sel, v: Id, k: Id) {}

        - "setFrameSize:" "v@:{CGSize=dd}"
        fn(me: Id, s: Sel, z: Size) {
            let up = method(class("__YXWebBase"), s).unwrap();
            std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel, Size)>(up)(me, s, z);
            place(me);
            let own = get(me, "own");
            if own != 0 {
                let bounds = msg!(me, "bounds", () -> Rect);
                msg!(own, "setFrame:", (Rect) -> (), bounds);
            }
        }

        - "drawRect:" "v@:{CGRect={CGPoint=dd}{CGSize=dd}}"
        fn(me: Id, s: Sel, r: Rect) {
            if get(me, "notice") != 0 {
                let p = get(me, "page");
                if get(me, "sent") != p {
                    set(me, "sent", p);
                    objc_retain(me);
                    on_main(move || {
                        listen(me, me);
                        objc_release(me);
                    });
                    if abroad(&text(p)) {
                        crate::mac::appkit::desk::open(&text(p));
                    }
                }
                msg!(
                    msg!(class("NSColor"), "windowBackgroundColor", () -> Id),
                    "setFill",
                    () -> ()
                );
                std::mem::transmute::<usize, unsafe extern "C" fn(Rect)>(
                    crate::mac::api("_NSRectFill").unwrap(),
                )(r);
            }
        }

        - "setAllowsLinkPreview:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setAllowsMagnification:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "setAllowsBackForwardNavigationGestures:" "v@:c"
        fn(me: Id, s: Sel, v: i8) {}

        - "viewWillMoveToWindow:" "v@:@"
        fn(me: Id, s: Sel, w: Id) {
            if w == 0 {
                listen(me, 0);
            }
        }

        - "acceptsFirstResponder" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "keyDown:" "v@:@"
        fn(me: Id, s: Sel, e: Id) {
            if msg!(e, "keyCode", () -> u16) == 53 && get(me, "notice") != 0 {
                close(me);
            } else {
                std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel, Id)>(
                    method(class("__YXWebBase"), s).unwrap(),
                )(me, s, e);
            }
        }

        - "_yxClose:" "v@:@"
        fn(me: Id, s: Sel, b: Id) {
            close(me);
        }

        - "_yxSite:" "v@:@"
        fn(me: Id, s: Sel, b: Id) {
            crate::mac::appkit::desk::open(SITE);
        }

        - "_yxOpen:" "v@:@"
        fn(me: Id, s: Sel, b: Id) {
            crate::mac::appkit::desk::open(&text(get(me, "page")));
        }
    }
}

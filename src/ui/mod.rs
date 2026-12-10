pub mod icon;

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSPopover,
    NSPopoverBehavior, NSStatusBar, NSStatusItem, NSVariableStatusItemLength, NSView,
    NSViewController, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView,
};
use objc2_foundation::{
    ns_string, NSNotification, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSRectEdge, NSSize, NSString, NSTimer,
};
use objc2_web_kit::{
    WKNavigation, WKNavigationDelegate, WKScriptMessage, WKScriptMessageHandler,
    WKUserContentController, WKWebView, WKWebViewConfiguration,
};

use crate::config::AppConfig;
use crate::launch_agent;
use crate::model::Snapshot;
use crate::providers;

const POPOVER_WIDTH: f64 = 340.0;
const INITIAL_HEIGHT: f64 = 276.0;
const AUTO_REFRESH_SECS: f64 = 120.0;
const STALE_ON_OPEN_SECS: u64 = 30;
const POPOVER_HTML: &str = include_str!("popover.html");

struct SharedState {
    config: Mutex<AppConfig>,
    latest: Mutex<Option<Snapshot>>,
    last_fetch: Mutex<Option<Instant>>,
    is_fetching: AtomicBool,
}

impl SharedState {
    fn new() -> Self {
        Self {
            config: Mutex::new(AppConfig::load()),
            latest: Mutex::new(None),
            last_fetch: Mutex::new(None),
            is_fetching: AtomicBool::new(false),
        }
    }
}

struct AppControllerIvars {
    status_item: RefCell<Option<Retained<NSStatusItem>>>,
    popover: RefCell<Option<Retained<NSPopover>>>,
    webview: RefCell<Option<Retained<WKWebView>>>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    webview_ready: Cell<bool>,
    shared: Arc<SharedState>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppControllerIvars]
    struct AppController;

    unsafe impl NSObjectProtocol for AppController {}

    unsafe impl NSApplicationDelegate for AppController {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn application_did_finish_launching(&self, _notification: &NSNotification) {
            let mtm = self.mtm();
            self.setup_ui(mtm);
            self.trigger_refresh(true);
        }
    }

    unsafe impl WKNavigationDelegate for AppController {
        #[unsafe(method(webView:didFinishNavigation:))]
        fn webview_did_finish_navigation(
            &self,
            _web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
        ) {
            self.ivars().webview_ready.set(true);
            self.push_latest_to_webview();
            if self.ivars().shared.is_fetching.load(Ordering::SeqCst) {
                self.eval_js("window.setLoading && window.setLoading(true);");
            }
        }
    }

    unsafe impl WKScriptMessageHandler for AppController {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive_script_message(
            &self,
            _user_content_controller: &WKUserContentController,
            message: &WKScriptMessage,
        ) {
            let body = unsafe { message.body() };
            let json_str: Option<String> = unsafe {
                let data: Option<Retained<objc2_foundation::NSData>> = msg_send![
                    objc2::class!(NSJSONSerialization),
                    dataWithJSONObject: &*body,
                    options: 0usize,
                    error: std::ptr::null_mut::<*mut objc2_foundation::NSError>()
                ];
                data.and_then(|d| {
                    let bytes = d.as_bytes_unchecked();
                    String::from_utf8(bytes.to_vec()).ok()
                })
            };

            let Some(raw) = json_str else {
                return;
            };
            let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                return;
            };
            let Some(action) = val.get("action").and_then(|v| v.as_str()) else {
                return;
            };

            match action {
                "refresh" => {
                    self.trigger_refresh(true);
                }
                "close" => {
                    if let Some(popover) = self.ivars().popover.borrow().as_ref() {
                        unsafe {
                            popover.performClose(None);
                        }
                    }
                }
                "quit" => {
                    let app = NSApplication::sharedApplication(self.mtm());
                    app.terminate(None);
                }
                "toggle_login_item" => {
                    let next = !launch_agent::is_enabled();
                    let _ = launch_agent::set_enabled(next);
                    if let Ok(mut guard) = self.ivars().shared.latest.lock() {
                        if let Some(snap) = guard.as_mut() {
                            snap.launch_at_login = launch_agent::is_enabled();
                        }
                    }
                    self.push_latest_to_webview();
                }
                "set_provider_visible" => {
                    let id = val.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let visible = val.get("visible").and_then(|v| v.as_bool()).unwrap_or(true);
                    let mut newly_enabled = false;
                    let updated_cfg = {
                        let mut cfg = self.ivars().shared.config.lock().unwrap();
                        let was_visible = cfg.is_visible(id);
                        cfg.set_visible(id, visible);
                        cfg.save();
                        if !was_visible && visible {
                            newly_enabled = true;
                        }
                        cfg.clone()
                    };

                    if let Ok(mut guard) = self.ivars().shared.latest.lock() {
                        if let Some(snap) = guard.as_mut() {
                            snap.config = updated_cfg.clone();
                            snap.providers.retain(|p| updated_cfg.is_visible(&p.id));
                        }
                    }
                    self.push_latest_to_webview();

                    if newly_enabled {
                        self.trigger_refresh(true);
                    }
                }
                "set_display_mode" => {
                    if let Some(mode) = val.get("mode").and_then(|v| v.as_str()) {
                        let normalized = if mode == "used" { "used" } else { "left" };
                        let updated_cfg = {
                            let mut cfg = self.ivars().shared.config.lock().unwrap();
                            cfg.display_mode = normalized.to_string();
                            cfg.save();
                            cfg.clone()
                        };
                        if let Ok(mut guard) = self.ivars().shared.latest.lock() {
                            if let Some(snap) = guard.as_mut() {
                                snap.config = updated_cfg;
                            }
                        }
                    }
                }
                "login" => {
                    if let Some(cmd) = val.get("command").and_then(|v| v.as_str()) {
                        open_terminal_login(cmd);
                        if let Some(popover) = self.ivars().popover.borrow().as_ref() {
                            unsafe {
                                popover.performClose(None);
                            }
                        }
                    }
                }
                "resize" => {
                    if let Some(h) = val.get("height").and_then(|v| v.as_f64()) {
                        let clamped = h.clamp(160.0, 680.0);
                        if let Some(popover) = self.ivars().popover.borrow().as_ref() {
                            popover.setContentSize(NSSize::new(POPOVER_WIDTH, clamped));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    impl AppController {
        #[unsafe(method(togglePopover:))]
        fn toggle_popover(&self, _sender: Option<&NSObject>) {
            let popover_ref = self.ivars().popover.borrow();
            let status_ref = self.ivars().status_item.borrow();
            let (Some(popover), Some(status_item)) = (popover_ref.as_ref(), status_ref.as_ref()) else {
                return;
            };

            if popover.isShown() {
                unsafe {
                    popover.performClose(None);
                }
                return;
            }

            let mtm = self.mtm();
            if let Some(button) = status_item.button(mtm) {
                let bounds = button.bounds();
                popover.showRelativeToRect_ofView_preferredEdge(
                    bounds,
                    &button,
                    NSRectEdge::MinY,
                );
                let app = NSApplication::sharedApplication(mtm);
                #[allow(deprecated)]
                app.activateIgnoringOtherApps(true);

                let is_stale = self
                    .ivars()
                    .shared
                    .last_fetch
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .map(|t| t.elapsed() >= Duration::from_secs(STALE_ON_OPEN_SECS))
                    .unwrap_or(true);

                if is_stale {
                    self.trigger_refresh(false);
                } else {
                    self.push_latest_to_webview();
                }
            }
        }

        #[unsafe(method(handleTimer:))]
        fn handle_timer(&self, _timer: &NSTimer) {
            self.trigger_refresh(false);
        }
    }
);

impl AppController {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(AppControllerIvars {
            status_item: RefCell::new(None),
            popover: RefCell::new(None),
            webview: RefCell::new(None),
            timer: RefCell::new(None),
            webview_ready: Cell::new(false),
            shared: Arc::new(SharedState::new()),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn setup_ui(&self, mtm: MainThreadMarker) {
        let status_bar = NSStatusBar::systemStatusBar();
        let status_item = status_bar.statusItemWithLength(NSVariableStatusItemLength);

        if let Some(button) = status_item.button(mtm) {
            let img = icon::create_menu_bar_icon();
            button.setImage(Some(&img));
            button.setToolTip(Some(ns_string!("Headroom")));
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(sel!(togglePopover:)));
            }
        }

        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(POPOVER_WIDTH, INITIAL_HEIGHT),
        );

        let effect_view = NSVisualEffectView::initWithFrame(mtm.alloc(), frame);
        effect_view.setMaterial(NSVisualEffectMaterial::Popover);
        effect_view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        effect_view.setState(NSVisualEffectState::Active);

        let (config, webview) = unsafe {
            let config = WKWebViewConfiguration::new(mtm);
            let ucc = WKUserContentController::new(mtm);
            let handler_proto: &objc2::runtime::ProtocolObject<dyn WKScriptMessageHandler> =
                objc2::runtime::ProtocolObject::from_ref(self);
            ucc.addScriptMessageHandler_name(handler_proto, ns_string!("headroom"));
            config.setUserContentController(&ucc);

            let webview = WKWebView::initWithFrame_configuration(mtm.alloc(), frame, &config);
            let nav_proto: &objc2::runtime::ProtocolObject<dyn WKNavigationDelegate> =
                objc2::runtime::ProtocolObject::from_ref(self);
            webview.setNavigationDelegate(Some(nav_proto));
            (config, webview)
        };
        let _ = config;

        unsafe {
            let false_num = NSNumber::new_bool(false);
            let _: () = msg_send![&webview, setValue: &*false_num, forKey: ns_string!("drawsBackground")];
            let _: () = msg_send![&webview, setAutoresizingMask: 18usize];
        }

        let html = NSString::from_str(POPOVER_HTML);
        unsafe {
            let _ = webview.loadHTMLString_baseURL(&html, None);
        }

        let effect_as_view: &NSView = &effect_view;
        effect_as_view.addSubview(&webview);

        let view_controller = NSViewController::new(mtm);
        view_controller.setView(effect_as_view);

        let popover = NSPopover::new(mtm);
        popover.setContentSize(NSSize::new(POPOVER_WIDTH, INITIAL_HEIGHT));
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setAnimates(true);
        popover.setContentViewController(Some(&view_controller));

        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                AUTO_REFRESH_SECS,
                self,
                sel!(handleTimer:),
                None,
                true,
            )
        };

        *self.ivars().status_item.borrow_mut() = Some(status_item);
        *self.ivars().popover.borrow_mut() = Some(popover);
        *self.ivars().webview.borrow_mut() = Some(webview);
        *self.ivars().timer.borrow_mut() = Some(timer);
    }

    fn trigger_refresh(&self, show_spinner: bool) {
        let shared = Arc::clone(&self.ivars().shared);
        if shared
            .is_fetching
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        if show_spinner && self.ivars().webview_ready.get() {
            self.eval_js("window.setLoading && window.setLoading(true);");
        }

        let controller_ptr = (self as *const AppController) as usize;

        thread::spawn(move || {
            let cfg = shared.config.lock().map(|g| g.clone()).unwrap_or_default();
            let mut snapshot = providers::fetch_all(&cfg);

            // Re-sync with latest config in case user toggled a provider while fetch was in-flight
            if let Ok(latest_cfg) = shared.config.lock() {
                snapshot.config = latest_cfg.clone();
                snapshot.providers.retain(|p| latest_cfg.is_visible(&p.id));
            }

            if let Ok(mut guard) = shared.latest.lock() {
                *guard = Some(snapshot);
            }
            if let Ok(mut guard) = shared.last_fetch.lock() {
                *guard = Some(Instant::now());
            }
            shared.is_fetching.store(false, Ordering::SeqCst);

            DispatchQueue::main().exec_async(move || {
                let controller = unsafe { &*(controller_ptr as *const AppController) };
                controller.push_latest_to_webview();
            });
        });
    }

    fn push_latest_to_webview(&self) {
        if !self.ivars().webview_ready.get() {
            return;
        }
        let snapshot = self
            .ivars()
            .shared
            .latest
            .lock()
            .ok()
            .and_then(|g| g.clone());
        if let Some(snap) = snapshot {
            if let Ok(json) = serde_json::to_string(&snap) {
                let script = format!("window.renderSnapshot && window.renderSnapshot({json});");
                self.eval_js(&script);
            }
        }
    }

    fn eval_js(&self, script: &str) {
        if let Some(webview) = self.ivars().webview.borrow().as_ref() {
            let ns_script = NSString::from_str(script);
            unsafe {
                webview.evaluateJavaScript_completionHandler(&ns_script, None);
            }
        }
    }
}

fn open_terminal_login(cmd: &str) {
    let safe_cmd = if cmd.contains("claude") {
        "claude auth login"
    } else if cmd.contains("codex") {
        "codex login"
    } else if cmd.contains("agy") {
        "agy"
    } else {
        return;
    };

    let script = format!(
        r#"tell application "Terminal"
activate
do script "export PATH=\"$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"; {safe_cmd}"
end tell"#
    );
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .spawn();
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("Headroom must run on the macOS main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let controller = AppController::new(mtm);
    let delegate_proto = objc2::runtime::ProtocolObject::from_ref(&*controller);
    app.setDelegate(Some(delegate_proto));

    let _keep_alive = controller;
    app.run();
}

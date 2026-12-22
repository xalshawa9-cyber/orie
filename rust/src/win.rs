//! The window: Oriel's interface in one WebView2 filling it, and a WebView2
//! per tab placed where the interface measured the page's card.
//!
//! Rule for `APP`: never call Windows or WebView2 while it is borrowed. Such
//! calls can come straight back into this file.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

use serde_json::{json, Value};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoTaskMemPWSTR,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, HistoryChangedEventHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, SourceChangedEventHandler,
    WebMessageReceivedEventHandler,
};
use windows::{
    core::{w, Error, Interface, Result, BOOL, PCWSTR, PWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, E_FAIL, HINSTANCE, HWND,
            LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::Gdi::{CreateSolidBrush, UpdateWindow},
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::GetModuleHandleW,
            Threading::CreateMutexW,
        },
        UI::{
            HiDpi::{
                GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            },
            Input::KeyboardAndMouse::{
                GetKeyState, ReleaseCapture, VK_CONTROL, VK_ESCAPE, VK_F5, VK_LEFT, VK_MENU,
                VK_RIGHT, VK_SHIFT,
            },
            Shell::SetCurrentProcessExplicitAppUserModelID,
            WindowsAndMessaging::*,
        },
    },
};

use crate::{
    bridge,
    model::{Effect, Model},
};

const CLASS_NAME: PCWSTR = w!("OrieNativeWindowV1");
const APP_ID: PCWSTR = w!("Orie.Browser.Standalone");
const BRIDGE_JS: &str = include_str!("../ui/bridge.js");
/// A shortcut, handled after WebView2's key event has returned.
const WM_ORIE_KEY: u32 = WM_APP + 1;

const KEY_FIELD: usize = 1;
const KEY_NEW: usize = 2;
const KEY_CLOSE: usize = 3;
const KEY_RELOAD: usize = 4;
const KEY_BACK: usize = 5;
const KEY_FORWARD: usize = 6;
const KEY_ESCAPE: usize = 7;

struct View {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
}

struct App {
    hwnd: HWND,
    model: Model,
    environment: Option<ICoreWebView2Environment>,
    interface: Option<View>,
    pages: HashMap<String, View>,
    /// Tabs whose page is being made.
    making: HashSet<String>,
    /// The page gets the keys once it is on screen.
    focus_page: bool,
    log: PathBuf,
    started: Instant,
    /// Startup events already in the log.
    logged: HashSet<&'static str>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn run() -> Result<()> {
    let started = Instant::now();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        SetCurrentProcessExplicitAppUserModelID(APP_ID)?;
    }

    let mutex_name = w!("Local\\OrieBrowser-7B7B0C7C-A1D4-45DC-9FA7-039F768E10DE");
    let mutex = unsafe { CreateMutexW(None, false, mutex_name)? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            if let Ok(existing) = FindWindowW(CLASS_NAME, PCWSTR::null()) {
                let _ = SetForegroundWindow(existing);
            }
            let _ = CloseHandle(mutex);
            CoUninitialize();
        }
        return Ok(());
    }

    let local = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| Error::new(E_FAIL, "LOCALAPPDATA is unavailable"))?;
    let data = local.join("Orie");
    let log = data.join("logs").join("startup.log");

    let instance = HINSTANCE(unsafe { GetModuleHandleW(None)? }.0);
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        // Dark from the first frame, before the interface has loaded.
        hbrBackground: unsafe { CreateSolidBrush(COLORREF(0x0014_1414)) },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    unsafe { RegisterClassW(&class) };
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            CLASS_NAME,
            w!("Orie"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            720,
            None,
            None,
            Some(instance),
            None,
        )?
    };

    let mut model = Model::new();
    if let Some(url) = env::args()
        .nth(1)
        .and_then(|a| crate::address::resolve_address(&a))
    {
        // The blank first tab goes where the command line says.
        let id = model.active.clone();
        if let Some(tab) = model.tab_mut(&id) {
            tab.title = url.clone();
            tab.url = url;
            tab.loading = true;
        }
    }
    APP.with(|app| {
        *app.borrow_mut() = Some(App {
            hwnd,
            model,
            environment: None,
            interface: None,
            pages: HashMap::new(),
            making: HashSet::new(),
            focus_page: false,
            log,
            started,
            logged: HashSet::new(),
        })
    });

    unsafe {
        // Ask for WM_NCCALCSIZE again, now that the window exists.
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
    }
    log_timing("window-visible");

    if let Err(error) = start(data.join("WebView2")) {
        show_error(&format!(
            "WebView2 could not start. Install the Microsoft Edge WebView2 Runtime from https://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{error}"
        ));
    }

    let mut message = MSG::default();
    let result = loop {
        match unsafe { GetMessageW(&mut message, None, 0, 0).0 } {
            -1 => break Err(Error::from_thread()),
            0 => break Ok(()),
            _ => unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    };

    let app = APP.with(|app| app.borrow_mut().take());
    if let Some(app) = app {
        for view in app.pages.values().chain(app.interface.iter()) {
            unsafe {
                let _ = view.controller.Close();
            }
        }
    }
    unsafe {
        let _ = CloseHandle(mutex);
        CoUninitialize();
    }
    result
}

/// Make the WebView2 environment, then the interface in it.
fn start(data: PathBuf) -> Result<()> {
    fs::create_dir_all(&data).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let folder = wide(&data.to_string_lossy());
    let handler =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|result, environment| {
            result?;
            let Some(environment) = environment else {
                show_error("WebView2 did not return an environment.");
                return Ok(());
            };
            with(|app| app.environment = Some(environment.clone()));
            make_controller(&environment, |view| {
                if let Err(error) = set_up_interface(view) {
                    show_error(&format!("Could not load the interface: {error}"));
                }
            })
        }));
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(folder.as_ptr()),
            None,
            &handler,
        )
    }
}

fn make_controller(
    environment: &ICoreWebView2Environment,
    done: impl FnOnce(View) + 'static,
) -> Result<()> {
    let Some(hwnd) = with(|app| app.hwnd) else {
        return Ok(());
    };
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            if let Err(error) = result {
                show_error(&format!("WebView2 could not make a view.\n\n{error}"));
                return Ok(());
            }
            let Some(controller) = controller else {
                return Ok(());
            };
            let webview = unsafe { controller.CoreWebView2()? };
            if let Ok(c) = controller.cast::<ICoreWebView2Controller2>() {
                unsafe {
                    c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                        A: 255,
                        R: 20,
                        G: 20,
                        B: 20,
                    })?;
                }
            }
            done(View {
                controller,
                webview,
            });
            Ok(())
        },
    ));
    unsafe { environment.CreateCoreWebView2Controller(hwnd, &handler) }
}

fn set_up_interface(view: View) -> Result<()> {
    let folder = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("ui")))
        .filter(|ui| ui.join("index.html").is_file())
        .ok_or_else(|| Error::new(E_FAIL, "the ui folder is missing; reinstall Orie"))?;
    let webview = view.webview.clone();
    let controller = view.controller.clone();
    let mut token = 0i64;

    unsafe {
        let settings = webview.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        // F5 and Ctrl+R must not reload the interface.
        if let Ok(s) = settings.cast::<ICoreWebView2Settings3>() {
            s.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        let path = wide(&folder.to_string_lossy());
        webview
            .cast::<ICoreWebView2_3>()?
            .SetVirtualHostNameToFolderMapping(
                w!("ui.orie.invalid"),
                PCWSTR(path.as_ptr()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
            )?;

        webview.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut source = PWSTR::null();
                let mut message = PWSTR::null();
                args.Source(&mut source)?;
                let source = take_pwstr(source);
                args.WebMessageAsJson(&mut message)?;
                from_interface(&source, &take_pwstr(message));
                Ok(())
            })),
            &mut token,
        )?;
        // Nothing but the interface is ever shown in this view.
        webview.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                if !take_pwstr(uri).starts_with(bridge::INTERFACE) {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    watch_keys(&controller)?;
    with(|app| app.interface = Some(view));
    layout();

    let script = CoTaskMemPWSTR::from(BRIDGE_JS);
    let page = webview.clone();
    let added =
        AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
            result?;
            unsafe { page.Navigate(w!("https://ui.orie.invalid/index.html?root=chrome"))? };
            // A tab given on the command line loads now.
            if let Some(Some((id, url))) = with(|app| {
                app.model
                    .active_tab()
                    .filter(|t| !t.empty())
                    .map(|t| (t.id.clone(), t.url.clone()))
            }) {
                run_effects(vec![Effect::Navigate(id, url)]);
            }
            Ok(())
        }));
    unsafe { webview.AddScriptToExecuteOnDocumentCreated(*script.as_ref().as_pcwstr(), &added) }
}

fn from_interface(source: &str, message: &str) {
    let Some(Some(answer)) = with(|app| bridge::respond(&mut app.model, source, message)) else {
        return;
    };
    post(&answer.reply);
    if log_once("interface-ready") {
        focus_current();
    }
    run_effects(answer.effects);
    sync(answer.changed);
}

fn post(message: &str) {
    if let Some(Some(webview)) = with(|app| app.interface.as_ref().map(|v| v.webview.clone())) {
        let message = wide(message);
        unsafe {
            let _ = webview.PostWebMessageAsJson(PCWSTR(message.as_ptr()));
        }
    }
}

/// A command from this side (a shortcut), as if the interface had sent it.
fn command(command: Value) {
    let mut effects = Vec::new();
    let ok = with(|app| app.model.command(&command, &mut effects).is_ok());
    if ok == Some(true) {
        run_effects(effects);
        sync(true);
    }
}

fn page(id: &str) -> Option<(ICoreWebView2Controller, ICoreWebView2)> {
    with(|app| {
        app.pages
            .get(id)
            .map(|v| (v.controller.clone(), v.webview.clone()))
    })
    .flatten()
}

fn run_effects(effects: Vec<Effect>) {
    let Some(hwnd) = with(|app| app.hwnd) else {
        return;
    };
    for effect in effects {
        match effect {
            Effect::Navigate(id, url) => match page(&id) {
                Some((_, webview)) => navigate(&id, &webview, &url),
                None => make_page(id),
            },
            Effect::Back(id) => {
                if let Some((_, w)) = page(&id) {
                    let _ = unsafe { w.GoBack() };
                }
            }
            Effect::Forward(id) => {
                if let Some((_, w)) = page(&id) {
                    let _ = unsafe { w.GoForward() };
                }
            }
            Effect::Reload(id) => {
                if let Some((_, w)) = page(&id) {
                    let _ = unsafe { w.Reload() };
                }
            }
            Effect::Stop(id) => {
                if let Some((_, w)) = page(&id) {
                    let _ = unsafe { w.Stop() };
                }
            }
            Effect::ClosePage(id) => {
                if let Some(Some(view)) = with(|app| app.pages.remove(&id)) {
                    let _ = unsafe { view.controller.Close() };
                }
            }
            Effect::Minimize => {
                let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
            }
            Effect::ToggleMaximize => {
                let how = if unsafe { IsZoomed(hwnd) }.as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                };
                let _ = unsafe { ShowWindow(hwnd, how) };
            }
            Effect::Close => {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            Effect::Drag => take_hold(hwnd, HTCAPTION),
            Effect::Resize(edge) => {
                let hit = match edge.as_str() {
                    "top" => HTTOP,
                    "bottom" => HTBOTTOM,
                    "left" => HTLEFT,
                    "right" => HTRIGHT,
                    "top-left" => HTTOPLEFT,
                    "top-right" => HTTOPRIGHT,
                    "bottom-left" => HTBOTTOMLEFT,
                    "bottom-right" => HTBOTTOMRIGHT,
                    _ => continue,
                };
                take_hold(hwnd, hit);
            }
            Effect::FocusInterface => {
                with(|app| app.focus_page = false);
                focus_interface();
            }
            Effect::FocusPage => {
                with(|app| app.focus_page = true);
            }
        }
    }
}

/// Hand a press in the interface to Windows' own move or size loop.
fn take_hold(hwnd: HWND, hit: u32) {
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
        let _ = ReleaseCapture();
        let packed = ((at.y as u32) << 16) | (at.x as u32 & 0xFFFF);
        let _ = PostMessageW(
            Some(hwnd),
            WM_NCLBUTTONDOWN,
            WPARAM(hit as usize),
            LPARAM(packed as i32 as isize),
        );
    }
}

fn navigate(id: &str, webview: &ICoreWebView2, url: &str) {
    let address = CoTaskMemPWSTR::from(url);
    if unsafe { webview.Navigate(*address.as_ref().as_pcwstr()) }.is_err() {
        with(|app| {
            if let Some(tab) = app.model.tab_mut(id) {
                tab.loading = false;
            }
        });
        sync(true);
    }
}

fn make_page(id: String) {
    let environment = with(|app| {
        if !app.making.insert(id.clone()) {
            return None;
        }
        app.environment.clone()
    })
    .flatten();
    let Some(environment) = environment else {
        return;
    };
    let made = make_controller(&environment, move |view| {
        // The tab may have been closed while its page was being made.
        let url = with(|app| {
            app.making.remove(&id);
            app.model.tab(&id).map(|t| t.url.clone())
        })
        .flatten();
        let Some(url) = url else {
            let _ = unsafe { view.controller.Close() };
            return;
        };
        if let Err(error) = watch_page(&id, &view) {
            show_error(&format!("Could not set up the page: {error}"));
        }
        let webview = view.webview.clone();
        let _ = unsafe { view.controller.SetIsVisible(false) };
        with(|app| app.pages.insert(id.clone(), view));
        navigate(&id, &webview, &url);
        sync(false);
    });
    if let Err(error) = made {
        show_error(&format!("Could not make a page: {error}"));
    }
}

/// Keep the tab's title, address and buttons in step with its page.
fn watch_page(id: &str, view: &View) -> Result<()> {
    fn change(id: &str, f: impl FnOnce(&mut crate::model::Tab)) {
        with(|app| {
            if let Some(tab) = app.model.tab_mut(id) {
                f(tab)
            }
        });
        sync(true);
    }
    let webview = &view.webview;
    let mut token = 0i64;
    unsafe {
        let tab = id.to_owned();
        webview.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |w, _| {
                let Some(w) = w else { return Ok(()) };
                let mut title = PWSTR::null();
                w.DocumentTitle(&mut title)?;
                let title = take_pwstr(title);
                change(&tab, |t| t.title = title);
                Ok(())
            })),
            &mut token,
        )?;
        let tab = id.to_owned();
        webview.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |w, _| {
                let Some(w) = w else { return Ok(()) };
                let mut source = PWSTR::null();
                w.Source(&mut source)?;
                let source = take_pwstr(source);
                if !source.is_empty() && source != "about:blank" {
                    change(&tab, |t| t.url = source);
                }
                Ok(())
            })),
            &mut token,
        )?;
        let tab = id.to_owned();
        webview.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, _| {
                change(&tab, |t| t.loading = true);
                Ok(())
            })),
            &mut token,
        )?;
        let tab = id.to_owned();
        webview.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, _| {
                change(&tab, |t| t.loading = false);
                log_once("page-loaded");
                Ok(())
            })),
            &mut token,
        )?;
        let tab = id.to_owned();
        webview.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |w, _| {
                let Some(w) = w else { return Ok(()) };
                let mut back = BOOL::default();
                let mut forward = BOOL::default();
                w.CanGoBack(&mut back)?;
                w.CanGoForward(&mut forward)?;
                change(&tab, |t| {
                    t.can_go_back = back.as_bool();
                    t.can_go_forward = forward.as_bool();
                });
                Ok(())
            })),
            &mut token,
        )?;
        // Links that ask for a new window open in a new tab.
        webview.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                args.SetHandled(true)?;
                if uri.starts_with("http://") || uri.starts_with("https://") {
                    command(json!({ "do": "tab.new", "url": uri }));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    watch_keys(&view.controller)
}

fn down(key: u16) -> bool {
    unsafe { GetKeyState(key as i32) < 0 }
}

fn watch_keys(controller: &ICoreWebView2Controller) -> Result<()> {
    let mut token = 0i64;
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
        let mut key = 0u32;
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut key)?;
        }
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
            && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        {
            return Ok(());
        }
        let (ctrl, alt, shift) = (down(VK_CONTROL.0), down(VK_MENU.0), down(VK_SHIFT.0));
        let key = key as u16;
        let letter = |c: char| ctrl && !alt && !shift && key == c as u16;
        let action = if letter('L') {
            KEY_FIELD
        } else if letter('T') {
            KEY_NEW
        } else if letter('W') {
            KEY_CLOSE
        } else if letter('R') || key == VK_F5.0 {
            KEY_RELOAD
        } else if alt && key == VK_LEFT.0 {
            KEY_BACK
        } else if alt && key == VK_RIGHT.0 {
            KEY_FORWARD
        } else if key == VK_ESCAPE.0 && with(|app| app.model.field_over_page()) == Some(true) {
            KEY_ESCAPE
        } else {
            return Ok(());
        };
        unsafe { args.SetHandled(true)? };
        // Other WebView2 calls are refused inside this event.
        if let Some(hwnd) = with(|app| app.hwnd) {
            unsafe { PostMessageW(Some(hwnd), WM_ORIE_KEY, WPARAM(action), LPARAM(0))? };
        }
        Ok(())
    }));
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }
}

fn focus_interface() {
    if let Some(Some(c)) = with(|app| app.interface.as_ref().map(|v| v.controller.clone())) {
        let _ = unsafe { c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
}

/// The keys to whatever should have them now.
fn focus_current() {
    let page = with(|app| {
        let shown = app.model.shown();
        shown
            .first()
            .and_then(|s| app.pages.get(&s.id))
            .map(|v| v.controller.clone())
    })
    .flatten();
    match page {
        Some(c) => {
            let _ = unsafe { c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
        }
        None => focus_interface(),
    }
}

/// Put the pages where they belong and, if asked, tell the interface.
fn sync(state: bool) {
    let Some((hwnd, message, views, focus, title)) = with(|app| {
        let shown = app.model.shown();
        let views: Vec<_> = app
            .pages
            .iter()
            .map(|(id, v)| {
                let slot = shown.iter().find(|s| &s.id == id).cloned();
                (v.controller.clone(), slot)
            })
            .collect();
        let focus = if app.focus_page {
            shown
                .first()
                .and_then(|s| app.pages.get(&s.id))
                .map(|v| v.controller.clone())
        } else {
            None
        };
        if focus.is_some() {
            app.focus_page = false;
        }
        let title = app.model.active_tab().map(|t| t.title.clone());
        let message = state.then(|| bridge::state_message(&mut app.model));
        (app.hwnd, message, views, focus, title)
    }) else {
        return;
    };

    let scale = unsafe { GetDpiForWindow(hwnd) } as f64 / 96.0;
    let px = |v: f64| (v * scale).round() as i32;
    for (controller, slot) in views {
        unsafe {
            match slot {
                Some(s) => {
                    let _ = controller.SetBounds(RECT {
                        left: px(s.x),
                        top: px(s.y),
                        right: px(s.x + s.width),
                        bottom: px(s.y + s.height),
                    });
                    let _ = controller.SetIsVisible(true);
                    log_once("page-shown");
                }
                None => {
                    let _ = controller.SetIsVisible(false);
                }
            }
        }
    }
    if let Some(c) = focus {
        let _ = unsafe { c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
    if let Some(title) = title {
        let title = wide(&format!("{title} - Orie"));
        let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(title.as_ptr())) };
    }
    if let Some(message) = message {
        post(&message);
    }
}

/// The interface fills the window.
fn layout() {
    let Some(Some((hwnd, controller))) = with(|app| {
        app.interface
            .as_ref()
            .map(|v| (app.hwnd, v.controller.clone()))
    }) else {
        return;
    };
    let mut rect = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &mut rect).is_ok() {
            let _ = controller.SetBounds(rect);
            let _ = controller.SetIsVisible(true);
        }
    }
}

fn controllers() -> Vec<ICoreWebView2Controller> {
    with(|app| {
        app.pages
            .values()
            .chain(app.interface.iter())
            .map(|v| v.controller.clone())
            .collect()
    })
    .unwrap_or_default()
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            // No title bar: the interface draws the window's buttons. The
            // side and bottom borders stay Windows' own.
            WM_NCCALCSIZE if wparam.0 != 0 => {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let top = params.rgrc[0].top;
                let result = DefWindowProcW(hwnd, message, wparam, lparam);
                if result.0 != 0 {
                    return result;
                }
                let frame = if IsZoomed(hwnd).as_bool() {
                    let dpi = GetDpiForWindow(hwnd);
                    GetSystemMetricsForDpi(SM_CYFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
                } else {
                    0
                };
                params.rgrc[0].top = top + frame;
                LRESULT(0)
            }
            WM_SIZE => {
                if wparam.0 == SIZE_MINIMIZED as usize {
                    // Nothing is drawn while nobody can see it.
                    for c in controllers() {
                        let _ = c.SetIsVisible(false);
                    }
                } else {
                    let zoomed = IsZoomed(hwnd).as_bool();
                    let changed =
                        with(|app| std::mem::replace(&mut app.model.maximized, zoomed) != zoomed);
                    layout();
                    sync(changed == Some(true));
                }
                LRESULT(0)
            }
            WM_MOVE => {
                for c in controllers() {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
                LRESULT(0)
            }
            WM_SETFOCUS => {
                focus_current();
                LRESULT(0)
            }
            WM_ORIE_KEY => {
                match wparam.0 {
                    KEY_FIELD => command(json!({ "do": "field.open" })),
                    KEY_NEW => command(json!({ "do": "tab.new" })),
                    KEY_CLOSE => command(json!({ "do": "tab.closeFront" })),
                    KEY_RELOAD => command(json!({ "do": "tab.reload" })),
                    KEY_BACK => command(json!({ "do": "tab.back" })),
                    KEY_FORWARD => command(json!({ "do": "tab.forward" })),
                    KEY_ESCAPE => command(json!({ "do": "field.close" })),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn log_timing(event: &str) {
    let Some((path, started)) = with(|app| (app.log.clone(), app.started)) else {
        return;
    };
    // A log that can't be written is no reason to stop the browser.
    let _ = write_line(
        &path,
        &format!("{} ms\t{event}", started.elapsed().as_millis()),
    );
}

fn write_line(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

/// Log `event` the first time it happens. True that time.
fn log_once(event: &'static str) -> bool {
    let first = with(|app| app.logged.insert(event)) == Some(true);
    if first {
        log_timing(event);
    }
    first
}

fn show_error(message: &str) {
    let hwnd = with(|app| app.hwnd);
    let caption = wide("Orie");
    let message = wide(message);
    unsafe {
        MessageBoxW(
            hwnd,
            PCWSTR(message.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

// Native window and first WebView2 page. See studio/01 §1.12, §1.19,
// studio/02 §2.1, §2.4, studio/03 §1.2, §1.6, and PIANO.md §3.

use std::{
    env,
    ffi::c_void,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
    thread,
    time::Instant,
};

use windows::{
    core::{w, Error, Result, PCWSTR, PWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT,
            RECT, WPARAM,
        },
        Graphics::{
            Direct2D::Common::{
                D2D1_ALPHA_MODE_UNKNOWN, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
            },
            Direct2D::{
                D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget,
                D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
                D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
                D2D1_RENDER_TARGET_PROPERTIES,
            },
            DirectWrite::{
                DWriteCreateFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
                DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM,
                DWRITE_MEASURING_MODE_NATURAL,
            },
            Dxgi::Common::DXGI_FORMAT_UNKNOWN,
            Gdi::{
                BeginPaint, EndPaint, GetSysColor, UpdateWindow, COLOR_WINDOW, COLOR_WINDOWTEXT,
                PAINTSTRUCT,
            },
        },
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::GetModuleHandleW,
            Threading::CreateMutexW,
        },
        UI::{
            Controls::{EM_SETCUEBANNER, EM_SETSEL},
            Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_L},
            Shell::{DefSubclassProc, SetCurrentProcessExplicitAppUserModelID, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
                GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW,
                GetWindowTextW, LoadCursorW, MessageBoxW, MoveWindow, PostMessageW,
                PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow,
                SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, CS_HREDRAW,
                CS_VREDRAW, CW_USEDEFAULT, ES_AUTOHSCROLL, GWLP_USERDATA, HMENU, IDC_ARROW,
                MB_ICONERROR, MB_OK, MSG, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE,
                WM_DESTROY, WM_NCCREATE, WM_PAINT, WM_SIZE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
                WS_EX_CLIENTEDGE, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
};

use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, CoTaskMemPWSTR,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, GetAvailableCoreWebView2BrowserVersionString,
        ICoreWebView2, ICoreWebView2Controller, COREWEBVIEW2_KEY_EVENT_KIND,
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    },
};

const CLASS_NAME: PCWSTR = w!("OrieNativeWindowV1");
const APP_ID: PCWSTR = w!("Orie.Browser.Standalone");
const ADDRESS_ID: usize = 1001;
const NAVIGATE_ID: usize = 1002;
const HEADER_HEIGHT: i32 = 64;
const WM_START_WEBVIEW: u32 = WM_APP + 1;

static STARTED: OnceLock<Instant> = OnceLock::new();

struct Graphics {
    d2d: ID2D1Factory,
    text: IDWriteTextFormat,
    target: Option<ID2D1HwndRenderTarget>,
}

struct AppState {
    address: HWND,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    pending_url: Option<String>,
    graphics: Option<Graphics>,
    data_dir: PathBuf,
    log_path: PathBuf,
    navigation_logged: bool,
}

pub fn run() -> Result<()> {
    let started = *STARTED.get_or_init(Instant::now);
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        SetCurrentProcessExplicitAppUserModelID(APP_ID)?;
    }

    let mutex_name = w!("Local\\OrieBrowser-7B7B0C7C-A1D4-45DC-9FA7-039F768E10DE");
    let mutex = unsafe { CreateMutexW(None, false, mutex_name)? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let existing = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) };
        if let Ok(existing) = existing {
            unsafe {
                let _ = SetForegroundWindow(existing);
            }
        }
        unsafe {
            let _ = CloseHandle(mutex);
            CoUninitialize();
        }
        return Ok(());
    }

    let local_app_data = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| {
            Error::new(
                windows::core::HRESULT(0x80004005u32 as i32),
                "LOCALAPPDATA is unavailable",
            )
        })?;
    let data_dir = local_app_data.join("Orie");
    let log_path = data_dir.join("logs").join("startup.log");
    let webview_data = data_dir.join("WebView2");

    let mut state = Box::new(AppState {
        address: HWND::default(),
        controller: None,
        webview: None,
        pending_url: env::args()
            .nth(1)
            .and_then(|arg| crate::resolve_address(&arg)),
        graphics: None,
        data_dir: webview_data,
        log_path: log_path.clone(),
        navigation_logged: false,
    });

    let instance = unsafe { GetModuleHandleW(None)? };
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        hInstance: HINSTANCE(instance.0),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&class);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            CLASS_NAME,
            w!("Orie"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            780,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            Some((&mut *state as *mut AppState).cast::<c_void>()),
        )?
    };

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        let _ = SetFocus(Some(state.address));
    }
    if let Some(url) = state.pending_url.clone() {
        let text = wide(&url);
        unsafe {
            let _ = SetWindowTextW(state.address, PCWSTR(text.as_ptr()));
        }
    }

    let data_dir = state.data_dir.clone();
    let startup_log = log_path.clone();
    let hwnd_value = hwnd.0 as isize;
    thread::spawn(move || {
        let dialog_hwnd = HWND(hwnd_value as *mut c_void);
        if let Err(error) = fs::create_dir_all(&data_dir) {
            show_runtime_error(
                dialog_hwnd,
                &format!("Could not create Orie data folder: {error}"),
            );
            return;
        }
        if let Err(error) = log_timing(&startup_log, started, "window-visible/address-ready") {
            show_runtime_error(
                dialog_hwnd,
                &format!("Could not write startup timing log: {error}"),
            );
        }
        unsafe {
            let _ = PostMessageW(Some(dialog_hwnd), WM_START_WEBVIEW, WPARAM(0), LPARAM(0));
        }
    });

    let mut message = MSG::default();
    let message_result = loop {
        let result = unsafe { GetMessageW(&mut message, None, 0, 0).0 };
        match result {
            -1 => break Err(Error::from_thread()),
            0 => break Ok(()),
            _ => unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    };

    drop(state);
    unsafe {
        let _ = CloseHandle(mutex);
        CoUninitialize();
    }
    message_result
}

fn start_webview(hwnd: HWND, data_dir: &Path) -> Result<()> {
    let mut browser_version = PWSTR::null();
    unsafe {
        GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut browser_version)?;
    }
    let _browser_version = take_pwstr(browser_version);
    let folder = wide(&data_dir.to_string_lossy());
    let environment_handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, environment| {
            if let Err(error) = result {
                show_runtime_error(
                    hwnd,
                    &format!(
                        "Microsoft Edge WebView2 Runtime is required. Download it from https://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{error}"
                    ),
                );
                return Ok(());
            }
            let Some(environment) = environment else {
                show_runtime_error(hwnd, "WebView2 did not return an environment.");
                return Ok(());
            };

            let controller_handler = CreateCoreWebView2ControllerCompletedHandler::create(
                Box::new(move |result, controller| {
                    if let Err(error) = result {
                        show_runtime_error(
                            hwnd,
                            &format!("WebView2 could not create the page view.\n\n{error}"),
                        );
                        return Ok(());
                    }
                    let Some(controller) = controller else {
                        show_runtime_error(hwnd, "WebView2 did not return a page controller.");
                        return Ok(());
                    };

                    let mut bounds = RECT::default();
                    unsafe {
                        GetClientRect(hwnd, &mut bounds)?;
                        controller.SetBounds(RECT {
                            left: 0,
                            top: HEADER_HEIGHT,
                            right: bounds.right,
                            bottom: bounds.bottom.max(HEADER_HEIGHT),
                        })?;
                        controller.SetIsVisible(true)?;
                    }
                    let webview = unsafe { controller.CoreWebView2()? };
                    unsafe {
                        webview
                            .Settings()?
                            .SetAreDefaultContextMenusEnabled(false)?;
                    }
                    let accelerator_handler = AcceleratorKeyPressedEventHandler::create(Box::new(
                        move |_controller, args| {
                            if let Some(args) = args {
                                let mut key_event_kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
                                let mut virtual_key = 0;
                                unsafe {
                                    args.KeyEventKind(&mut key_event_kind)?;
                                    args.VirtualKey(&mut virtual_key)?;
                                    if key_event_kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                        && virtual_key == VK_L.0 as u32
                                        && GetKeyState(VK_CONTROL.0 as i32) < 0
                                    {
                                        if let Some(state) = state_mut(hwnd) {
                                            args.SetHandled(true)?;
                                            focus_address(state.address);
                                        }
                                    }
                                }
                            }
                            Ok(())
                        },
                    ));
                    let mut accelerator_token = 0;
                    unsafe {
                        controller.add_AcceleratorKeyPressed(
                            &accelerator_handler,
                            &mut accelerator_token,
                        )?;
                    }

                    if let Some(state) = state_mut(hwnd) {
                        state.controller = Some(controller);
                        state.webview = Some(webview.clone());
                        if let Some(url) = state.pending_url.take() {
                            if let Err(error) = navigate(&webview, &url) {
                                show_runtime_error(hwnd, &format!("Could not navigate: {error}"));
                            }
                        } else if let Err(error) = show_start_page(&webview) {
                            show_runtime_error(
                                hwnd,
                                &format!("Could not show the start page: {error}"),
                            );
                        }
                        let started = *STARTED.get_or_init(Instant::now);
                        if let Err(error) =
                            log_timing(&state.log_path, started, "webview-controller-ready")
                        {
                            show_runtime_error(
                                hwnd,
                                &format!("Could not write startup timing log: {error}"),
                            );
                        }
                    }
                    Ok(())
                }),
            );
            unsafe {
                environment.CreateCoreWebView2Controller(hwnd, &controller_handler)?;
            }
            Ok(())
        },
    ));

    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(folder.as_ptr()),
            None,
            &environment_handler,
        )?;
    }
    Ok(())
}

fn navigate(webview: &ICoreWebView2, url: &str) -> Result<()> {
    let url = CoTaskMemPWSTR::from(url);
    unsafe { webview.Navigate(*url.as_ref().as_pcwstr()) }
}

fn show_start_page(webview: &ICoreWebView2) -> Result<()> {
    let background = unsafe { GetSysColor(COLOR_WINDOW) };
    let foreground = unsafe { GetSysColor(COLOR_WINDOWTEXT) };
    let background = format!(
        "#{:02x}{:02x}{:02x}",
        background & 0xFF,
        (background >> 8) & 0xFF,
        (background >> 16) & 0xFF
    );
    let foreground = format!(
        "#{:02x}{:02x}{:02x}",
        foreground & 0xFF,
        (foreground >> 8) & 0xFF,
        (foreground >> 16) & 0xFF
    );
    let html = format!(
        "<!doctype html><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\"><style>\
         html,body{{min-height:100%;margin:0;background:{background};color:{foreground};font-family:'Segoe UI',sans-serif}}\
         body{{display:grid;place-items:center}}main{{text-align:center}}h1{{font-size:2rem;font-weight:500}}\
         p{{opacity:.72}}</style><main><h1>Orie</h1><p>Search or enter an address above.</p></main>"
    );
    let html = CoTaskMemPWSTR::from(html.as_str());
    unsafe { webview.NavigateToString(*html.as_ref().as_pcwstr()) }
}

fn focus_address(address: HWND) {
    unsafe {
        let _ = SetFocus(Some(address));
        SendMessageW(address, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
}

fn state_mut(hwnd: HWND) -> Option<&'static mut AppState> {
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;
    unsafe { pointer.as_mut() }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_NCCREATE {
            let create =
                &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let Some(state) = state_mut(hwnd) else {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        };

        match message {
            WM_CREATE => {
                if let Err(error) = create_chrome(hwnd, state) {
                    show_runtime_error(hwnd, &format!("Could not create the address bar: {error}"));
                    return LRESULT(-1);
                }
                LRESULT(0)
            }
            WM_SIZE => {
                layout_chrome(hwnd, state);
                if let Some(target) = state
                    .graphics
                    .as_ref()
                    .and_then(|graphics| graphics.target.as_ref())
                {
                    let mut rect = RECT::default();
                    if GetClientRect(hwnd, &mut rect).is_ok() {
                        let _ = target.Resize(&D2D_SIZE_U {
                            width: rect.right.max(1) as u32,
                            height: rect.bottom.max(1) as u32,
                        });
                    }
                }
                if let Some(controller) = &state.controller {
                    let mut rect = RECT::default();
                    if GetClientRect(hwnd, &mut rect).is_ok() {
                        let _ = controller.SetBounds(RECT {
                            left: 0,
                            top: HEADER_HEIGHT,
                            right: rect.right,
                            bottom: rect.bottom.max(HEADER_HEIGHT),
                        });
                    }
                }
                LRESULT(0)
            }
            WM_START_WEBVIEW => {
                if let Err(error) = start_webview(hwnd, &state.data_dir) {
                    show_runtime_error(hwnd, &format!("WebView2 could not start: {error}"));
                }
                LRESULT(0)
            }
            WM_COMMAND if wparam.0 & 0xFFFF == NAVIGATE_ID => {
                let text = get_text(state.address);
                if let Some(url) = crate::resolve_address(&text) {
                    let address_text = wide(&url);
                    let _ = SetWindowTextW(state.address, PCWSTR(address_text.as_ptr()));
                    if let Some(webview) = &state.webview {
                        if let Err(error) = navigate(webview, &url) {
                            show_runtime_error(hwnd, &format!("Could not navigate: {error}"));
                        }
                    } else {
                        state.pending_url = Some(url);
                    }
                    if !state.navigation_logged {
                        state.navigation_logged = true;
                        if let Some(started) = STARTED.get() {
                            if let Err(error) =
                                log_timing(&state.log_path, *started, "first-navigation-start")
                            {
                                show_runtime_error(
                                    hwnd,
                                    &format!("Could not write startup timing log: {error}"),
                                );
                            }
                        }
                    }
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut paint);
                paint_chrome(hwnd, state);
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn create_chrome(hwnd: HWND, state: &mut AppState) -> Result<()> {
    let address = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        w!("EDIT"),
        w!(""),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        150,
        15,
        700,
        34,
        Some(hwnd),
        Some(HMENU(ADDRESS_ID as *mut c_void)),
        Some(HINSTANCE(GetModuleHandleW(None)?.0)),
        None,
    )?;
    SendMessageW(
        address,
        EM_SETCUEBANNER,
        Some(WPARAM(1)),
        Some(LPARAM(w!("Search or enter address").0 as isize)),
    );
    let _ = SetWindowSubclass(address, Some(address_subclass), 1, hwnd.0 as usize);
    state.address = address;
    state.graphics = create_graphics().ok();
    layout_chrome(hwnd, state);
    Ok(())
}

unsafe fn create_graphics() -> Result<Graphics> {
    let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
    let dwrite: windows::Win32::Graphics::DirectWrite::IDWriteFactory =
        DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
    let text = dwrite.CreateTextFormat(
        w!("Segoe UI"),
        None,
        DWRITE_FONT_WEIGHT_MEDIUM,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        13.0,
        w!("en-us"),
    )?;
    Ok(Graphics {
        d2d,
        text,
        target: None,
    })
}

unsafe fn layout_chrome(hwnd: HWND, state: &AppState) {
    if state.address.is_invalid() {
        return;
    }
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_ok() {
        let width = (rect.right - 174).max(120);
        let _ = MoveWindow(state.address, 150, 15, width, 34, true);
    }
}

unsafe fn paint_chrome(hwnd: HWND, state: &mut AppState) {
    let Some(graphics) = &mut state.graphics else {
        return;
    };
    let mut client = RECT::default();
    if GetClientRect(hwnd, &mut client).is_err() {
        return;
    }
    if graphics.target.is_none() {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_UNKNOWN,
                alphaMode: D2D1_ALPHA_MODE_UNKNOWN,
            },
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: client.right.max(1) as u32,
                height: client.bottom.max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        graphics.target = graphics
            .d2d
            .CreateHwndRenderTarget(&props, &hwnd_props)
            .ok();
    }
    let Some(target) = &graphics.target else {
        return;
    };

    let background = D2D1_COLOR_F {
        r: 0.957,
        g: 0.957,
        b: 0.957,
        a: 1.0,
    };
    let ink = D2D1_COLOR_F {
        r: 0.09,
        g: 0.09,
        b: 0.09,
        a: 1.0,
    };
    let Ok(brush) = target.CreateSolidColorBrush(&ink, None) else {
        return;
    };
    target.BeginDraw();
    target.Clear(Some(&background));
    let label = D2D_RECT_F {
        left: 24.0,
        top: 20.0,
        right: 132.0,
        bottom: 44.0,
    };
    let label_text: Vec<u16> = "Orie".encode_utf16().collect();
    let _ = target.DrawText(
        &label_text,
        &graphics.text,
        &label,
        &brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );
    let divider = D2D_RECT_F {
        left: 0.0,
        top: HEADER_HEIGHT as f32 - 1.0,
        right: client.right as f32,
        bottom: HEADER_HEIGHT as f32,
    };
    let _ = target.FillRectangle(&divider, &brush);
    let _ = target.EndDraw(None, None);
}

unsafe extern "system" fn address_subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    parent_data: usize,
) -> LRESULT {
    if message == windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN
        && wparam.0 == VK_L.0 as usize
        && unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 }
    {
        focus_address(hwnd);
        return LRESULT(0);
    }
    if message == windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN
        && wparam.0 == windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN.0 as usize
    {
        let parent = HWND(parent_data as *mut c_void);
        SendMessageW(
            parent,
            WM_COMMAND,
            Some(WPARAM(NAVIGATE_ID)),
            Some(LPARAM(hwnd.0 as isize)),
        );
        return LRESULT(0);
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

fn get_text(hwnd: HWND) -> String {
    unsafe {
        let length = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut text = vec![0u16; length + 1];
        let read = GetWindowTextW(hwnd, &mut text) as usize;
        String::from_utf16_lossy(&text[..read])
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn log_timing(path: &Path, started: Instant, event: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{} ms\t{event}", started.elapsed().as_millis())
}

fn show_runtime_error(hwnd: HWND, message: &str) {
    let caption = wide("Orie");
    let message = wide(message);
    unsafe {
        let _ = MessageBoxW(
            Some(hwnd),
            PCWSTR(message.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

//! Icono nativo en la bandeja del sistema de Windows (System Tray `^`) con menú contextual.
//! Corre en su propio hilo Win32 (`0%` CPU en reposo) y despierta a `egui` vía `request_repaint`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowLauncher,
    LaunchGame,
    KillGame,
    ExitLauncher,
}

#[cfg(windows)]
pub mod imp {
    use super::TrayAction;
    use eframe::egui;
    use std::ffi::c_void;
    use std::mem;
    use std::ptr;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Mutex;
    use std::thread;

    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type Hicon = *mut c_void;
    type Hmenu = *mut c_void;
    type Atom = u16;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;

    const WM_APP: u32 = 0x8000;
    const WM_NULL: u32 = 0x0000;
    const WM_CLOSE: u32 = 0x0010;
    const WM_TRAYICON: u32 = WM_APP + 1;
    const WM_APP_SHOW_ICON: u32 = WM_APP + 2;
    const WM_APP_HIDE_ICON: u32 = WM_APP + 3;
    const WM_DESTROY: u32 = 0x0002;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_GRAYED: u32 = 0x0000_0001;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_NONOTIFY: u32 = 0x0080;
    const TPM_RETURNCMD: u32 = 0x0100;

    const SW_SHOWNOACTIVATE: i32 = 4;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const ID_SHOW: usize = 1001;
    const ID_LAUNCH: usize = 1002;
    const ID_KILL: usize = 1003;
    const ID_EXIT: usize = 1004;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: Wparam,
        l_param: Lparam,
        time: u32,
        pt: Point,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: Hicon,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: Hicon,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lpModuleName: *const u16) -> Hinstance;
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetProcessWorkingSetSize(hProcess: *mut c_void, dwMinimumWorkingSetSize: usize, dwMaximumWorkingSetSize: usize) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dwMessage: u32, lpData: *mut NotifyIconDataW) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(lpWndClass: *const WndClassW) -> Atom;
        fn CreateWindowExW(
            dwExStyle: u32,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: u32,
            x: i32,
            y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: Hwnd,
            hMenu: Hmenu,
            hInstance: Hinstance,
            lpParam: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hWnd: Hwnd, Msg: u32, wParam: Wparam, lParam: Lparam) -> Lresult;
        fn GetMessageW(lpMsg: *mut Msg, hWnd: Hwnd, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
        fn TranslateMessage(lpMsg: *const Msg) -> i32;
        fn DispatchMessageW(lpMsg: *const Msg) -> Lresult;
        fn PostMessageW(hWnd: Hwnd, Msg: u32, wParam: Wparam, lParam: Lparam) -> i32;
        fn DestroyWindow(hWnd: Hwnd) -> i32;
        fn PostQuitMessage(nExitCode: i32);
        fn LoadIconW(hInstance: Hinstance, lpIconName: *const u16) -> Hicon;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(hMenu: Hmenu, uFlags: u32, uIDNewItem: usize, lpNewItem: *const u16) -> i32;
        fn DestroyMenu(hMenu: Hmenu) -> i32;
        fn TrackPopupMenu(
            hMenu: Hmenu,
            uFlags: u32,
            x: i32,
            y: i32,
            nReserved: i32,
            hWnd: Hwnd,
            prcRect: *const c_void,
        ) -> i32;
        fn GetCursorPos(lpPoint: *mut Point) -> i32;
        fn SetForegroundWindow(hWnd: Hwnd) -> i32;
        fn ShowWindow(hWnd: Hwnd, nCmdShow: i32) -> i32;
        fn IsWindowVisible(hWnd: Hwnd) -> i32;
        fn IsIconic(hWnd: Hwnd) -> i32;
        fn GetWindowTextW(hWnd: Hwnd, lpString: *mut u16, nMaxCount: i32) -> i32;
        fn GetClassNameW(hWnd: Hwnd, lpClassName: *mut u16, nMaxCount: i32) -> i32;
        fn GetWindowThreadProcessId(hWnd: Hwnd, lpdwProcessId: *mut u32) -> u32;
        fn EnumWindows(lpEnumFunc: extern "system" fn(Hwnd, Lparam) -> i32, lParam: Lparam) -> i32;
    }

    struct TrayShared {
        tx: Sender<TrayAction>,
        egui_ctx: egui::Context,
        tray_hwnd: usize,
        desired_visible: bool,
        game_running: bool,
    }

    static SHARED: Mutex<Option<TrayShared>> = Mutex::new(None);

    struct FindHwndCtx {
        target_pid: u32,
        exclude_hwnd: usize,
        found: usize,
    }

    extern "system" fn enum_find_launcher_cb(hwnd: Hwnd, lparam: Lparam) -> i32 {
        unsafe {
            let ctx = &mut *(lparam as *mut FindHwndCtx);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == ctx.target_pid && (hwnd as usize) != ctx.exclude_hwnd {
                let mut cls = [0u16; 64];
                let clen = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
                if clen > 0 {
                    let cname = String::from_utf16_lossy(&cls[..clen as usize]);
                    if cname == "ConsoleWindowClass" || cname == "ReloadedLauncherTrayClass" {
                        return 1;
                    }
                }
                let mut buf = [0u16; 160];
                let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if len > 0 {
                    let title = String::from_utf16_lossy(&buf[..len as usize]);
                    if title == "Pokémon Reloaded Launcher (OpenGMK 64-bit)"
                        || title.starts_with("Pokémon Reloaded Launcher")
                    {
                        ctx.found = hwnd as usize;
                        return 0;
                    }
                }
            }
            1
        }
    }

    fn find_launcher_hwnd(exclude_tray: usize) -> Option<Hwnd> {
        unsafe {
            let mut ctx = FindHwndCtx {
                target_pid: GetCurrentProcessId(),
                exclude_hwnd: exclude_tray,
                found: 0,
            };
            EnumWindows(enum_find_launcher_cb, &mut ctx as *mut FindHwndCtx as Lparam);
            if ctx.found != 0 {
                Some(ctx.found as Hwnd)
            } else {
                None
            }
        }
    }

    /// Libera páginas inactivas de RAM en Windows al ocultar el launcher en bandeja o jugar.
    pub fn trim_working_set() {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    /// Despierta la ventana principal del launcher y fuerza un repintado de `egui` (seguro desde hilos).
    pub fn wake_launcher_window() {
        let (tray_hwnd, egui_ctx) = match SHARED.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(s) => (s.tray_hwnd, Some(s.egui_ctx.clone())),
                None => (0, None),
            },
            Err(_) => (0, None),
        };
        if let Some(hwnd) = find_launcher_hwnd(tray_hwnd) {
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }
        if let Some(ctx) = egui_ctx {
            ctx.request_repaint();
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn emit_action(action: TrayAction) {
        let (tray_hwnd, egui_ctx) = {
            if let Ok(guard) = SHARED.lock() {
                if let Some(shared) = guard.as_ref() {
                    let _ = shared.tx.send(action);
                    (shared.tray_hwnd, Some(shared.egui_ctx.clone()))
                } else {
                    (0, None)
                }
            } else {
                (0, None)
            }
        };

        if let Some(launcher_hwnd) = find_launcher_hwnd(tray_hwnd) {
            unsafe {
                match action {
                    TrayAction::ShowLauncher => {
                        if IsIconic(launcher_hwnd) != 0 {
                            ShowWindow(launcher_hwnd, SW_RESTORE);
                        } else {
                            ShowWindow(launcher_hwnd, SW_SHOW);
                        }
                        SetForegroundWindow(launcher_hwnd);
                    }
                    TrayAction::LaunchGame | TrayAction::KillGame => {
                        // Una ventana oculta no recibe WM_PAINT en Win32: mostrar sin robar foco para procesar el frame.
                        if IsWindowVisible(launcher_hwnd) == 0 {
                            ShowWindow(launcher_hwnd, SW_SHOWNOACTIVATE);
                        }
                    }
                    TrayAction::ExitLauncher => {
                        if IsWindowVisible(launcher_hwnd) == 0 {
                            ShowWindow(launcher_hwnd, SW_SHOWNOACTIVATE);
                        }
                    }
                }
            }
        }

        if let Some(ctx) = egui_ctx {
            ctx.request_repaint();
        }
    }

    unsafe fn build_notify_icon_data(hwnd: Hwnd) -> NotifyIconDataW {
        let h_instance = GetModuleHandleW(ptr::null());
        let h_icon = LoadIconW(h_instance, 1usize as *const u16);
        let mut nid: NotifyIconDataW = mem::zeroed();
        nid.cb_size = mem::size_of::<NotifyIconDataW>() as u32;
        nid.hwnd = hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_TRAYICON;
        nid.h_icon = h_icon;
        let tip = "Pokémon Reloaded Launcher (OpenGMK)";
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            nid.sz_tip[i] = ch;
        }
        nid
    }

    extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
        unsafe {
            match msg {
                WM_APP_SHOW_ICON => {
                    let mut nid = build_notify_icon_data(hwnd);
                    Shell_NotifyIconW(NIM_DELETE, &mut nid);
                    Shell_NotifyIconW(NIM_ADD, &mut nid);
                    0
                }
                WM_APP_HIDE_ICON => {
                    let mut nid = build_notify_icon_data(hwnd);
                    Shell_NotifyIconW(NIM_DELETE, &mut nid);
                    0
                }
                WM_CLOSE => {
                    let mut nid = build_notify_icon_data(hwnd);
                    Shell_NotifyIconW(NIM_DELETE, &mut nid);
                    DestroyWindow(hwnd);
                    0
                }
                WM_TRAYICON => {
                    let ev = (l_param as u32) & 0xFFFF;
                    if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                        emit_action(TrayAction::ShowLauncher);
                    } else if ev == WM_RBUTTONUP {
                        let running = SHARED
                            .lock()
                            .ok()
                            .and_then(|g| g.as_ref().map(|s| s.game_running))
                            .unwrap_or(false);
                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let s1 = to_wide("Abrir Reloaded Launcher");
                            let s2 = to_wide("Iniciar Pokémon Reloaded");
                            let s3 = to_wide("Detener OpenGMK");
                            let s4 = to_wide("Salir del Launcher");
                            let launch_flags = if running { MF_STRING | MF_GRAYED } else { MF_STRING };
                            let kill_flags = if running { MF_STRING } else { MF_STRING | MF_GRAYED };
                            AppendMenuW(menu, MF_STRING, ID_SHOW, s1.as_ptr());
                            AppendMenuW(menu, launch_flags, ID_LAUNCH, s2.as_ptr());
                            AppendMenuW(menu, kill_flags, ID_KILL, s3.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                            AppendMenuW(menu, MF_STRING, ID_EXIT, s4.as_ptr());

                            let mut pt = Point { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            let cmd = TrackPopupMenu(
                                menu,
                                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                ptr::null(),
                            );
                            PostMessageW(hwnd, WM_NULL, 0, 0);
                            DestroyMenu(menu);

                            match cmd as usize {
                                ID_SHOW => emit_action(TrayAction::ShowLauncher),
                                ID_LAUNCH => emit_action(TrayAction::LaunchGame),
                                ID_KILL => emit_action(TrayAction::KillGame),
                                ID_EXIT => emit_action(TrayAction::ExitLauncher),
                                _ => {}
                            }
                        }
                    }
                    0
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, w_param, l_param),
            }
        }
    }

    pub struct SystemTray {
        rx: Receiver<TrayAction>,
        thread_handle: Option<thread::JoinHandle<()>>,
    }

    impl SystemTray {
        pub fn start(egui_ctx: egui::Context) -> Self {
            let (tx, rx) = mpsc::channel();
            if let Ok(mut guard) = SHARED.lock() {
                *guard = Some(TrayShared {
                    tx,
                    egui_ctx,
                    tray_hwnd: 0,
                    desired_visible: false,
                    game_running: false,
                });
            }

            let handle = thread::spawn(|| unsafe {
                let h_instance = GetModuleHandleW(ptr::null());
                let class_name = to_wide("ReloadedLauncherTrayClass");
                let wc = WndClassW {
                    style: 0,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance,
                    h_icon: ptr::null_mut(),
                    h_cursor: ptr::null_mut(),
                    hbr_background: ptr::null_mut(),
                    lpsz_menu_name: ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    to_wide("ReloadedTray").as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    h_instance,
                    ptr::null_mut(),
                );
                if hwnd.is_null() {
                    return;
                }
                let mut show_initially = false;
                if let Ok(mut guard) = SHARED.lock() {
                    if let Some(shared) = guard.as_mut() {
                        shared.tray_hwnd = hwnd as usize;
                        show_initially = shared.desired_visible;
                    }
                }

                // Por defecto (app abierta o minimizada normalmente en barra de tareas) NO se muestra
                // el icono en bandeja (^). Solo aparece cuando el usuario cierra a bandeja.
                let mut nid = build_notify_icon_data(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
                if show_initially {
                    Shell_NotifyIconW(NIM_ADD, &mut nid);
                }

                let mut msg: Msg = mem::zeroed();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                Shell_NotifyIconW(NIM_DELETE, &mut nid);
            });

            Self {
                rx,
                thread_handle: Some(handle),
            }
        }

        pub fn set_game_running(&self, running: bool) {
            if let Ok(mut guard) = SHARED.lock() {
                if let Some(shared) = guard.as_mut() {
                    shared.game_running = running;
                }
            }
        }

        /// Muestra u oculta el icono pequeño en la bandeja del sistema (^).
        pub fn set_icon_visible(&self, visible: bool) {
            let hwnd = if let Ok(mut guard) = SHARED.lock() {
                if let Some(shared) = guard.as_mut() {
                    shared.desired_visible = visible;
                    shared.tray_hwnd
                } else {
                    0
                }
            } else {
                0
            };
            if hwnd != 0 {
                unsafe {
                    PostMessageW(
                        hwnd as Hwnd,
                        if visible { WM_APP_SHOW_ICON } else { WM_APP_HIDE_ICON },
                        0,
                        0,
                    );
                }
            }
        }

        pub fn poll_actions(&self) -> Vec<TrayAction> {
            let mut out = Vec::new();
            while let Ok(act) = self.rx.try_recv() {
                out.push(act);
            }
            out
        }
    }

    impl Drop for SystemTray {
        fn drop(&mut self) {
            let hwnd = if let Ok(mut guard) = SHARED.lock() {
                guard.take().map(|s| s.tray_hwnd).unwrap_or(0)
            } else {
                0
            };
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as Hwnd, WM_CLOSE, 0, 0);
                }
            }
            if let Some(handle) = self.thread_handle.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(not(windows))]
pub mod imp {
    use super::TrayAction;
    use eframe::egui;
    pub struct SystemTray;
    pub fn trim_working_set() {}
    pub fn wake_launcher_window() {}
    impl SystemTray {
        pub fn start(_ctx: egui::Context) -> Self {
            Self
        }
        pub fn set_game_running(&self, _running: bool) {}
        pub fn set_icon_visible(&self, _visible: bool) {}
        pub fn poll_actions(&self) -> Vec<TrayAction> {
            Vec::new()
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::ffi::c_void;
    use std::mem;
    use std::ptr;

    const WM_PAINT: u32 = 0x000F;
    const PM_REMOVE: u32 = 0x0001;
    const RDW_INTERNALPAINT: u32 = 0x0002;
    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;

    #[repr(C)]
    struct TestPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct TestMsg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: TestPoint,
    }

    #[repr(C)]
    struct TestWndClassW {
        style: u32,
        lpfn_wnd_proc: extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lpModuleName: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(lpWndClass: *const TestWndClassW) -> u16;
        fn CreateWindowExW(
            dwExStyle: u32,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: u32,
            x: i32,
            y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: *mut c_void,
            hMenu: *mut c_void,
            hInstance: *mut c_void,
            lpParam: *mut c_void,
        ) -> *mut c_void;
        fn DestroyWindow(hWnd: *mut c_void) -> i32;
        fn DefWindowProcW(hWnd: *mut c_void, Msg: u32, wParam: usize, lParam: isize) -> isize;
        fn PeekMessageW(lpMsg: *mut TestMsg, hWnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
        fn RedrawWindow(hWnd: *mut c_void, lprcUpdate: *const c_void, hrgnUpdate: *mut c_void, flags: u32) -> i32;
        fn ShowWindow(hWnd: *mut c_void, nCmdShow: i32) -> i32;
    }

    extern "system" fn dummy_proc(h: *mut c_void, m: u32, w: usize, l: isize) -> isize {
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    #[test]
    fn hidden_window_does_not_receive_wm_paint_from_redraw_window() {
        unsafe {
            let h_inst = GetModuleHandleW(ptr::null());
            let cls: Vec<u16> = "ReloadedHiddenPaintTest\0".encode_utf16().collect();
            let wc = TestWndClassW {
                style: 0,
                lpfn_wnd_proc: dummy_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: h_inst,
                h_icon: ptr::null_mut(),
                h_cursor: ptr::null_mut(),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: cls.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                cls.as_ptr(),
                0, // oculta (sin WS_VISIBLE), igual que Visible(false)
                0, 0, 100, 100,
                ptr::null_mut(), ptr::null_mut(), h_inst, ptr::null_mut(),
            );
            assert!(!hwnd.is_null());
            ShowWindow(hwnd, SW_HIDE);

            // Vaciar cola inicial despachando mensajes para validar posibles WM_PAINT
            let mut msg: TestMsg = mem::zeroed();
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                DefWindowProcW(msg.hwnd, msg.message, msg.w_param, msg.l_param);
            }

            // Simular lo que hace winit::Window::request_redraw() ante egui_ctx.request_repaint()
            RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT);

            let mut got_paint_hidden = false;
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_PAINT {
                    got_paint_hidden = true;
                }
                DefWindowProcW(msg.hwnd, msg.message, msg.w_param, msg.l_param);
            }
            assert!(!got_paint_hidden, "Una ventana oculta en Win32 no recibe WM_PAINT");

            // Al hacerla visible sin robar foco, RedrawWindow SÍ entrega WM_PAINT
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                DefWindowProcW(msg.hwnd, msg.message, msg.w_param, msg.l_param);
            }
            RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT);
            let mut got_paint_visible = false;
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_PAINT {
                    got_paint_visible = true;
                }
                DefWindowProcW(msg.hwnd, msg.message, msg.w_param, msg.l_param);
            }
            assert!(got_paint_visible, "Una ventana visible sí recibe WM_PAINT");
            DestroyWindow(hwnd);
        }
    }
}

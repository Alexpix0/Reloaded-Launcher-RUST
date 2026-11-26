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
    const WM_TRAYICON: u32 = WM_APP + 1;
    const WM_COMMAND: u32 = 0x0111;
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
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;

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
    }

    struct TrayShared {
        tx: Sender<TrayAction>,
        egui_ctx: egui::Context,
    }

    static SHARED: Mutex<Option<TrayShared>> = Mutex::new(None);

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn emit_action(action: TrayAction) {
        if let Ok(guard) = SHARED.lock() {
            if let Some(shared) = guard.as_ref() {
                let _ = shared.tx.send(action);
                shared.egui_ctx.request_repaint();
            }
        }
    }

    extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
        unsafe {
            match msg {
                WM_TRAYICON => {
                    let ev = (l_param as u32) & 0xFFFF;
                    if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                        emit_action(TrayAction::ShowLauncher);
                    } else if ev == WM_RBUTTONUP {
                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let s1 = to_wide("Abrir Reloaded Launcher");
                            let s2 = to_wide("Iniciar Pokémon Reloaded");
                            let s3 = to_wide("Detener OpenGMK");
                            let s4 = to_wide("Salir del Launcher");
                            AppendMenuW(menu, MF_STRING, ID_SHOW, s1.as_ptr());
                            AppendMenuW(menu, MF_STRING, ID_LAUNCH, s2.as_ptr());
                            AppendMenuW(menu, MF_STRING, ID_KILL, s3.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                            AppendMenuW(menu, MF_STRING, ID_EXIT, s4.as_ptr());

                            let mut pt = Point { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(
                                menu,
                                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                ptr::null(),
                            );
                            DestroyMenu(menu);
                        }
                    }
                    0
                }
                WM_COMMAND => {
                    match w_param & 0xFFFF {
                        ID_SHOW => emit_action(TrayAction::ShowLauncher),
                        ID_LAUNCH => emit_action(TrayAction::LaunchGame),
                        ID_KILL => emit_action(TrayAction::KillGame),
                        ID_EXIT => emit_action(TrayAction::ExitLauncher),
                        _ => {}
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
    }

    impl SystemTray {
        pub fn start(egui_ctx: egui::Context) -> Self {
            let (tx, rx) = mpsc::channel();
            if let Ok(mut guard) = SHARED.lock() {
                *guard = Some(TrayShared { tx, egui_ctx });
            }

            thread::spawn(|| unsafe {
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

                // Cargar icono embebido recurso ID 1 (generado por build.rs)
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

                Shell_NotifyIconW(NIM_ADD, &mut nid);

                let mut msg: Msg = mem::zeroed();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                Shell_NotifyIconW(NIM_DELETE, &mut nid);
            });

            Self { rx }
        }

        pub fn poll_actions(&self) -> Vec<TrayAction> {
            let mut out = Vec::new();
            while let Ok(act) = self.rx.try_recv() {
                out.push(act);
            }
            out
        }
    }
}

#[cfg(not(windows))]
pub mod imp {
    use super::TrayAction;
    use eframe::egui;
    pub struct SystemTray;
    impl SystemTray {
        pub fn start(_ctx: egui::Context) -> Self {
            Self
        }
        pub fn poll_actions(&self) -> Vec<TrayAction> {
            Vec::new()
        }
    }
}

//! Utilidades Win32 para extraer en tiempo de ejecución el icono nativo del `.exe`
//! local de Pokémon Reloaded y aplicarlo a la ventana activa de OpenGMK (`WM_SETICON`),
//! manteniendo el repositorio 100% libre de assets propietarios.

#[cfg(windows)]
pub mod imp {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    type Hwnd = *mut c_void;
    type Hicon = *mut c_void;
    type Lparam = isize;
    type Wparam = usize;
    type Lresult = isize;

    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const GCLP_HICON: i32 = -14;
    const GCLP_HICONSM: i32 = -34;

    #[link(name = "shell32")]
    extern "system" {
        fn ExtractIconExW(
            lpszFile: *const u16,
            nIconIndex: i32,
            phiconLarge: *mut Hicon,
            phiconSmall: *mut Hicon,
            nIcons: u32,
        ) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lpEnumFunc: extern "system" fn(Hwnd, Lparam) -> i32, lParam: Lparam) -> i32;
        fn GetWindowThreadProcessId(hWnd: Hwnd, lpdwProcessId: *mut u32) -> u32;
        fn IsWindowVisible(hWnd: Hwnd) -> i32;
        fn SendMessageW(hWnd: Hwnd, Msg: u32, wParam: Wparam, lParam: Lparam) -> Lresult;
        fn SetClassLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> usize;
        fn DestroyIcon(hIcon: Hicon) -> i32;
    }

    pub struct ExtractedIcons {
        large: Hicon,
        small: Hicon,
    }

    unsafe impl Send for ExtractedIcons {}

    impl Drop for ExtractedIcons {
        fn drop(&mut self) {
            unsafe {
                if !self.large.is_null() {
                    DestroyIcon(self.large);
                }
                if !self.small.is_null() && self.small != self.large {
                    DestroyIcon(self.small);
                }
            }
        }
    }

    struct EnumState {
        target_pid: u32,
        large: Hicon,
        small: Hicon,
        applied_count: usize,
    }

    extern "system" fn enum_windows_cb(hwnd: Hwnd, lparam: Lparam) -> i32 {
        unsafe {
            let state = &mut *(lparam as *mut EnumState);
            let mut win_pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut win_pid);
            if win_pid == state.target_pid && IsWindowVisible(hwnd) != 0 {
                if !state.large.is_null() {
                    SetClassLongPtrW(hwnd, GCLP_HICON, state.large as isize);
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG, state.large as isize);
                }
                if !state.small.is_null() {
                    SetClassLongPtrW(hwnd, GCLP_HICONSM, state.small as isize);
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL, state.small as isize);
                }
                state.applied_count += 1;
            }
            1
        }
    }

    /// Extrae el icono del `.exe` del juego y espera hasta aplicar `WM_SETICON` a la ventana del PID.
    /// Devuelve el guard `ExtractedIcons` para mantener vivos los HICON mientras corre el juego.
    pub fn apply_game_exe_icon(pid: u32, game_exe: &Path, stop: Arc<AtomicBool>) -> Option<ExtractedIcons> {
        if !game_exe.is_file() || stop.load(Ordering::Relaxed) {
            return None;
        }

        let wide: Vec<u16> = game_exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut large: Hicon = ptr::null_mut();
        let mut small: Hicon = ptr::null_mut();
        let extracted = unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut large, &mut small, 1) };
        if extracted == 0 || (large.is_null() && small.is_null()) {
            return None;
        }
        if small.is_null() {
            small = large;
        }
        if large.is_null() {
            large = small;
        }

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut state = EnumState {
            target_pid: pid,
            large,
            small,
            applied_count: 0,
        };

        while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
            unsafe {
                EnumWindows(enum_windows_cb, (&mut state as *mut EnumState) as Lparam);
            }
            if state.applied_count > 0 {
                // Reaplicar una vez más tras 250ms por si ramen inicializa ventana secundaria
                thread::sleep(Duration::from_millis(250));
                if !stop.load(Ordering::Relaxed) {
                    unsafe {
                        EnumWindows(enum_windows_cb, (&mut state as *mut EnumState) as Lparam);
                    }
                }
                break;
            }
            thread::sleep(Duration::from_millis(80));
        }

        Some(ExtractedIcons { large, small })
    }
}

#[cfg(not(windows))]
pub mod imp {
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    pub struct ExtractedIcons;
    pub fn apply_game_exe_icon(_pid: u32, _game_exe: &Path, _stop: Arc<AtomicBool>) -> Option<ExtractedIcons> {
        None
    }
}

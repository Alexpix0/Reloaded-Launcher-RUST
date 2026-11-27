//! Envoltorio seguro en Rust sobre `native/win_opt.c` (sonda DXGI, energía temporal, GPU HKCU y WinHTTP nativo).

use crate::config::{FpsMode, RendererBackend};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct HardwareInfo {
    pub total_ram_mb: u64,
    pub avail_ram_mb: u64,
    pub vram_mb: u64,
    pub cpu_threads: u32,
    pub is_dedicated_gpu: bool,
    pub gpu_name: String,
}

impl Default for HardwareInfo {
    fn default() -> Self {
        Self {
            total_ram_mb: 0,
            avail_ram_mb: 0,
            vram_mb: 0,
            cpu_threads: 4,
            is_dedicated_gpu: false,
            gpu_name: "GPU Estándar".to_string(),
        }
    }
}

impl HardwareInfo {
    /// Recomienda el FPS y backend gráfico óptimo según RAM, VRAM e hilos de CPU detectados.
    pub fn recommend_profile(&self) -> (FpsMode, RendererBackend, &'static str) {
        if self.is_dedicated_gpu && self.vram_mb >= 1024 && self.total_ram_mb >= 8000 {
            (
                FpsMode::Fps120,
                RendererBackend::Dx12,
                "GPU dedicada >= 1 GB VRAM: 120 FPS + DX12 WGPU recomendado",
            )
        } else if self.total_ram_mb >= 4096 && self.cpu_threads >= 4 {
            (
                FpsMode::Fps60,
                RendererBackend::Auto,
                "Equipo equilibrado: 60 FPS + Auto (ANGLE/DXGI)",
            )
        } else {
            (
                FpsMode::Fps60,
                RendererBackend::Angle,
                "Gráficos integrados / RAM ajustada: 60 FPS + ANGLE D3D11",
            )
        }
    }
}

/// Restaura automáticamente el plan de energía previo de Windows al cerrar el juego o soltar el guard.
#[derive(Debug, Default)]
pub struct PowerPlanGuard {
    prev_guid: [u8; 16],
    active: bool,
}

impl Drop for PowerPlanGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

impl PowerPlanGuard {
    pub fn restore(&mut self) {
        if self.active {
            imp::restore_power_plan(&self.prev_guid);
            self.active = false;
        }
    }
}

pub fn probe_hardware() -> HardwareInfo {
    imp::probe_hardware()
}

pub fn enable_temp_high_performance() -> PowerPlanGuard {
    let mut guard = PowerPlanGuard::default();
    if imp::enable_high_perf(&mut guard.prev_guid) {
        guard.active = true;
    }
    guard
}

pub fn pin_high_perf_gpu_for_exe(exe_path: &Path) -> bool {
    imp::set_gpu_pref_hkcu(exe_path)
}

pub fn http_get_https(host: &str, port: u16, path: &str) -> Result<String, String> {
    let bytes = imp::http_get_bytes(host, port, path, 64 * 1024)?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub fn http_get_bytes(host: &str, port: u16, path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    imp::http_get_bytes(host, port, path, max_bytes)
}

#[cfg(windows)]
mod imp {
    use super::HardwareInfo;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[repr(C)]
    struct RawHardwareInfo {
        total_ram_mb: u64,
        avail_ram_mb: u64,
        vram_mb: u64,
        cpu_threads: u32,
        is_nvidia_or_amd: u32,
        gpu_name: [u8; 128],
    }

    extern "C" {
        fn winopt_probe_hardware(out: *mut RawHardwareInfo) -> i32;
        fn winopt_enable_high_perf_power(prev_guid_16: *mut u8) -> i32;
        fn winopt_restore_power_plan(prev_guid_16: *const u8) -> i32;
        fn winopt_set_gpu_high_perf_hkcu(exe_path_w: *const u16) -> i32;
        fn winopt_http_get_https(
            host_w: *const u16,
            port: u16,
            path_w: *const u16,
            out_buf: *mut u8,
            out_cap: i32,
            out_len: *mut i32,
        ) -> i32;
    }

    fn to_wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn probe_hardware() -> HardwareInfo {
        let mut raw = RawHardwareInfo {
            total_ram_mb: 0,
            avail_ram_mb: 0,
            vram_mb: 0,
            cpu_threads: 4,
            is_nvidia_or_amd: 0,
            gpu_name: [0u8; 128],
        };
        let ok = unsafe { winopt_probe_hardware(&mut raw) };
        if ok == 0 {
            return HardwareInfo::default();
        }
        let end = raw.gpu_name.iter().position(|&b| b == 0).unwrap_or(raw.gpu_name.len());
        let gpu_name = String::from_utf8_lossy(&raw.gpu_name[..end]).trim().to_string();
        HardwareInfo {
            total_ram_mb: raw.total_ram_mb,
            avail_ram_mb: raw.avail_ram_mb,
            vram_mb: raw.vram_mb,
            cpu_threads: raw.cpu_threads.max(1),
            is_dedicated_gpu: raw.is_nvidia_or_amd != 0,
            gpu_name: if gpu_name.is_empty() { "GPU DXGI".to_string() } else { gpu_name },
        }
    }

    pub fn enable_high_perf(prev_guid: &mut [u8; 16]) -> bool {
        unsafe { winopt_enable_high_perf_power(prev_guid.as_mut_ptr()) != 0 }
    }

    pub fn restore_power_plan(prev_guid: &[u8; 16]) {
        unsafe {
            let _ = winopt_restore_power_plan(prev_guid.as_ptr());
        }
    }

    pub fn set_gpu_pref_hkcu(exe_path: &Path) -> bool {
        let abs = std::fs::canonicalize(exe_path).unwrap_or_else(|_| exe_path.to_path_buf());
        let cleaned = abs.to_string_lossy();
        let cleaned = cleaned.strip_prefix(r"\\?\").unwrap_or(&cleaned);
        let wide: Vec<u16> = std::ffi::OsStr::new(cleaned)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe { winopt_set_gpu_high_perf_hkcu(wide.as_ptr()) != 0 }
    }

    pub fn http_get_bytes(host: &str, port: u16, path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        let h_w = to_wide_z(host);
        let p_w = to_wide_z(path);
        let cap = max_bytes.clamp(1024, 4 * 1024 * 1024);
        let mut buf = vec![0u8; cap];
        let mut len: i32 = 0;
        let ok = unsafe {
            winopt_http_get_https(
                h_w.as_ptr(),
                port,
                p_w.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as i32,
                &mut len,
            )
        };
        if ok != 0 && len > 0 {
            let n = (len as usize).min(buf.len());
            buf.truncate(n);
            Ok(buf)
        } else {
            Err(format!("WinHTTP fallo consultando {}:{}{}", host, port, path))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::HardwareInfo;
    use std::path::Path;

    pub fn probe_hardware() -> HardwareInfo {
        HardwareInfo::default()
    }
    pub fn enable_high_perf(_prev_guid: &mut [u8; 16]) -> bool {
        false
    }
    pub fn restore_power_plan(_prev_guid: &[u8; 16]) {}
    pub fn set_gpu_pref_hkcu(_exe_path: &Path) -> bool {
        false
    }
    pub fn http_get_bytes(_host: &str, _port: u16, _path: &str, _max_bytes: usize) -> Result<Vec<u8>, String> {
        Err("WinHTTP disponible solo en Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_probe_returns_valid_specs_and_profile() {
        let info = probe_hardware();
        assert!(info.cpu_threads >= 1);
        assert!(!info.gpu_name.is_empty());
        let (_fps, _backend, desc) = info.recommend_profile();
        assert!(!desc.is_empty());
    }
}

//! Diagnóstico offline y pruebas locales de puente Clean-Room (`reloaded-cleanroom`).
//! Jamás realiza conexiones automáticas a servidores externos.

use reloaded_cleanroom::{team, trade, wcfg, z063_sec};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CleanroomSpecsSummary {
    pub wcfg_fields: usize,
    pub trade_fields: usize,
    pub sec_secret_lines: usize,
}

pub fn get_cleanroom_summary() -> CleanroomSpecsSummary {
    let _ = z063_sec::UNIT_SEPARATOR;
    CleanroomSpecsSummary {
        wcfg_fields: wcfg::FIELD_COUNT,
        trade_fields: trade::FIELD_COUNT,
        sec_secret_lines: team::SECRET_LINE_COUNT,
    }
}

/// Prueba local 100% offline sobre `127.0.0.1:0` para verificar salud de sockets TCP en el equipo.
pub fn run_local_loopback_selftest() -> Result<String, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Bind falló: {}", e))?;
    let addr = listener.local_addr().map_err(|e| format!("LocalAddr falló: {}", e))?;

    let handle = thread::spawn(move || {
        if let Ok((mut srv, _)) = listener.accept() {
            let mut buf = [0u8; 16];
            if let Ok(n) = srv.read(&mut buf) {
                let _ = srv.write_all(&buf[..n]);
            }
        }
    });

    let started = Instant::now();
    let mut client = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("Connect loopback falló: {}", e))?;
    let payload = b"ROZ_PING";
    client.write_all(payload).map_err(|e| format!("Write falló: {}", e))?;
    let mut reply = [0u8; 8];
    client.read_exact(&mut reply).map_err(|e| format!("Read falló: {}", e))?;
    let _ = handle.join();

    if &reply == payload {
        Ok(format!(
            "Loopback TCP {} verificado en {:.2} ms (protocolo limpio).",
            addr,
            started.elapsed().as_secs_f64() * 1000.0
        ))
    } else {
        Err("Respuesta inesperada en loopback TCP.".to_string())
    }
}

/// Comprueba latencia TCP manual hacia un host:puerto introducido explícitamente por el usuario.
pub fn probe_tcp_endpoint(host: &str, port: u16) -> Result<String, String> {
    let target = format!("{}:{}", host.trim(), port);
    let addrs: Vec<SocketAddr> = target
        .to_socket_addrs()
        .map_err(|e| format!("No se pudo resolver '{}': {}", target, e))?
        .collect();
    let Some(first) = addrs.first() else {
        return Err(format!("Sin direcciones para '{}'.", target));
    };

    let started = Instant::now();
    let _stream = TcpStream::connect_timeout(first, Duration::from_secs(3))
        .map_err(|e| format!("Sin respuesta de {}: {}", first, e))?;
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(format!("Conectado a {} en {:.1} ms.", first, ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_tcp_selftest_passes() {
        let res = run_local_loopback_selftest();
        assert!(res.is_ok(), "Loopback selftest failed: {:?}", res);
        let summary = get_cleanroom_summary();
        assert_eq!(summary.wcfg_fields, 37);
        assert_eq!(summary.trade_fields, 49);
    }
}

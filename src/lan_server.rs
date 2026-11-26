//! Mini-servidor Relay / LAN TCP + Auto-descubrimiento UDP para jugar de a 2 o más
//! en el mismo Wi-Fi (con o sin internet) o vía Hotspot compartido de Windows.
//! Opera 100% offline usando el protocolo de texto plano ROZ/Zibelan (`reloaded-cleanroom`).

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_LAN_PORT: u16 = 7777;
pub const LAN_DISCOVERY_PORT: u16 = 7778;

#[derive(Debug, Clone)]
pub struct DiscoveredLanRoom {
    pub addr: String,
    pub host_name: String,
    pub room: String,
    pub players: usize,
}

#[derive(Debug, Clone)]
pub struct LocalIpEntry {
    pub ip: String,
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct LanServerSnapshot {
    pub port: u16,
    pub player_names: Vec<String>,
    pub logs: Vec<String>,
}

struct PeerConn {
    id: u64,
    name: String,
    room: String,
    last_pos: Option<(String, String, String, String)>, // (room, x, y, state)
    stream: TcpStream,
}

struct ServerShared {
    running: AtomicBool,
    next_id: AtomicU64,
    next_req_id: AtomicU64,
    host_name: Mutex<String>,
    default_room: Mutex<String>,
    game_dir: Option<PathBuf>,
    peers: Mutex<HashMap<u64, PeerConn>>,
    pending_reqs: Mutex<HashMap<u64, (u64, u64)>>, // req_id -> (sender_id, target_id)
    logs: Mutex<VecDeque<String>>,
}

impl ServerShared {
    fn push_log(&self, line: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            if logs.len() >= 60 {
                logs.pop_front();
            }
            logs.push_back(line.into());
        }
    }

    fn send_line_to(&self, target_id: u64, line: &str) {
        if let Ok(mut peers) = self.peers.lock() {
            if let Some(peer) = peers.get_mut(&target_id) {
                let _ = peer.stream.write_all(line.as_bytes());
                let _ = peer.stream.write_all(b"\n");
                let _ = peer.stream.flush();
            }
        }
    }

    fn broadcast_room(&self, room: &str, exclude_id: u64, line: &str) {
        if let Ok(mut peers) = self.peers.lock() {
            for (&id, peer) in peers.iter_mut() {
                if id != exclude_id && peer.room == room {
                    let _ = peer.stream.write_all(line.as_bytes());
                    let _ = peer.stream.write_all(b"\n");
                    let _ = peer.stream.flush();
                }
            }
        }
    }
}

pub struct LanServerHandle {
    pub port: u16,
    shared: Arc<ServerShared>,
}

impl LanServerHandle {
    /// Inicia el servidor Relay LAN en `0.0.0.0:<port>` (o `127.0.0.1:0` en tests si `enable_udp == false`).
    pub fn start(
        port: u16,
        room: String,
        host_name: String,
        game_dir: Option<PathBuf>,
        enable_udp: bool,
    ) -> Result<Self, String> {
        let bind_addr = if port == 0 {
            "127.0.0.1:0".to_string()
        } else {
            format!("0.0.0.0:{}", port)
        };
        let listener = TcpListener::bind(&bind_addr)
            .map_err(|e| format!("No se pudo abrir puerto TCP {}: {}", bind_addr, e))?;
        let actual_port = listener
            .local_addr()
            .map_err(|e| format!("local_addr falló: {}", e))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("set_nonblocking falló: {}", e))?;

        let shared = Arc::new(ServerShared {
            running: AtomicBool::new(true),
            next_id: AtomicU64::new(1),
            next_req_id: AtomicU64::new(1),
            host_name: Mutex::new(host_name),
            default_room: Mutex::new(room.clone()),
            game_dir,
            peers: Mutex::new(HashMap::new()),
            pending_reqs: Mutex::new(HashMap::new()),
            logs: Mutex::new(VecDeque::new()),
        });
        shared.push_log(format!(
            "Sala LAN '{}' escuchando en TCP :{} (sin internet requerido).",
            room, actual_port
        ));

        // Hilo TCP principal
        let shared_tcp = Arc::clone(&shared);
        thread::spawn(move || {
            while shared_tcp.running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, addr)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                        let id = shared_tcp.next_id.fetch_add(1, Ordering::Relaxed);
                        let s_client = Arc::clone(&shared_tcp);
                        thread::spawn(move || handle_client(s_client, id, stream, addr));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(e) => {
                        shared_tcp.push_log(format!("Error accept TCP: {}", e));
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        });

        // Hilo UDP discovery (para que otros PCs en el mismo Wi-Fi / Hotspot encuentren la sala solos)
        if enable_udp {
            let shared_udp = Arc::clone(&shared);
            thread::spawn(move || {
                let Ok(sock) = UdpSocket::bind(format!("0.0.0.0:{}", LAN_DISCOVERY_PORT)) else {
                    shared_udp.push_log(format!(
                        "Aviso: puerto UDP {} ocupado (el TCP :{} sigue activo manualmente).",
                        LAN_DISCOVERY_PORT, actual_port
                    ));
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
                let mut buf = [0u8; 256];
                while shared_udp.running.load(Ordering::Relaxed) {
                    if let Ok((len, src)) = sock.recv_from(&mut buf) {
                        let msg = String::from_utf8_lossy(&buf[..len]);
                        if msg.trim() == "RELOADED_LAN_PING" {
                            let host = shared_udp
                                .host_name
                                .lock()
                                .map(|g| g.clone())
                                .unwrap_or_else(|_| "Host".to_string());
                            let rm = shared_udp
                                .default_room
                                .lock()
                                .map(|g| g.clone())
                                .unwrap_or_else(|_| "mundo".to_string());
                            let count = shared_udp.peers.lock().map(|g| g.len()).unwrap_or(0);
                            let reply = format!(
                                "RELOADED_LAN_OFFER|{}|{}|{}|{}",
                                actual_port,
                                rm.replace('|', " "),
                                host.replace('|', " "),
                                count
                            );
                            let _ = sock.send_to(reply.as_bytes(), src);
                        }
                    }
                }
            });
        }

        Ok(Self {
            port: actual_port,
            shared,
        })
    }

    pub fn stop(&self) {
        self.shared.running.store(false, Ordering::Relaxed);
        if let Ok(mut peers) = self.shared.peers.lock() {
            for (_, p) in peers.iter_mut() {
                let _ = p.stream.shutdown(std::net::Shutdown::Both);
            }
            peers.clear();
        }
        self.shared.push_log("Sala LAN detenida.");
    }

    pub fn snapshot(&self) -> LanServerSnapshot {
        let player_names = self
            .shared
            .peers
            .lock()
            .map(|g| g.values().map(|p| format!("{} (#{})", p.name, p.id)).collect())
            .unwrap_or_default();
        let logs = self
            .shared
            .logs
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default();
        LanServerSnapshot {
            port: self.port,
            player_names,
            logs,
        }
    }
}

impl Drop for LanServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_client(shared: Arc<ServerShared>, id: u64, stream: TcpStream, addr: SocketAddr) {
    let Ok(write_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut joined_room = String::from("mundo");
    let mut registered = false;
    let mut line = String::new();

    while shared.running.load(Ordering::Relaxed) {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
                if trimmed.is_empty() {
                    continue;
                }
                let mut parts = trimmed.splitn(2, ' ');
                let cmd = parts.next().unwrap_or("");
                let rest = parts.next().unwrap_or("");

                match cmd {
                    "WVER" | "WBUILD" | "WTID" | "WTSPR" => {}
                    "HELLO" => {
                        let _ = register_peer(&shared, id, "Jugador", "mundo", &write_stream);
                        registered = true;
                        shared.send_line_to(id, &format!("WELCOME {}", id));
                    }
                    "WJOIN" | "JOIN" => {
                        let mut jp = rest.splitn(3, ' ');
                        let room = jp.next().filter(|s| !s.is_empty()).unwrap_or("mundo").to_string();
                        let name = jp.next().filter(|s| !s.is_empty()).unwrap_or("Jugador").to_string();
                        joined_room = room.clone();
                        register_peer(&shared, id, &name, &room, &write_stream);
                        registered = true;

                        shared.send_line_to(id, &format!("WOK {}", id));
                        shared.push_log(format!("{} (#{}) conectado desde {} [{}]", name, id, addr.ip(), room));

                        // Enviar posiciones existentes en la sala al recién llegado
                        let existing: Vec<String> = shared
                            .peers
                            .lock()
                            .map(|peers| {
                                peers
                                    .iter()
                                    .filter(|(&pid, p)| pid != id && p.room == room)
                                    .filter_map(|(&pid, p)| {
                                        p.last_pos.as_ref().map(|(r, x, y, st)| {
                                            if st.is_empty() {
                                                format!("WP {} {} {} {} {}", pid, r, x, y, p.name)
                                            } else {
                                                format!("WP {} {} {} {} {} {}", pid, r, x, y, p.name, st)
                                            }
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        for wp in existing {
                            shared.send_line_to(id, &wp);
                        }
                    }
                    "WPOS" => {
                        let mut wp = rest.splitn(4, ' ');
                        let rm = wp.next().unwrap_or(&joined_room).to_string();
                        let x = wp.next().unwrap_or("0").to_string();
                        let y = wp.next().unwrap_or("0").to_string();
                        let st = wp.next().unwrap_or("").to_string();

                        let mut sender_name = String::from("Jugador");
                        if let Ok(mut peers) = shared.peers.lock() {
                            if let Some(p) = peers.get_mut(&id) {
                                sender_name = p.name.clone();
                                p.last_pos = Some((rm.clone(), x.clone(), y.clone(), st.clone()));
                            }
                        }
                        let out = if st.is_empty() {
                            format!("WP {} {} {} {} {}", id, rm, x, y, sender_name)
                        } else {
                            format!("WP {} {} {} {} {} {}", id, rm, x, y, sender_name, st)
                        };
                        shared.broadcast_room(&joined_room, id, &out);
                    }
                    "WSAY" => {
                        shared.broadcast_room(&joined_room, id, &format!("WSAY {} {}", id, rest));
                        shared.push_log(format!("[{}] #{}: {}", joined_room, id, rest));
                    }
                    "WREQ" => {
                        let mut rp = rest.splitn(3, ' ');
                        if let Ok(target_id) = rp.next().unwrap_or("").parse::<u64>() {
                            let kind = rp.next().unwrap_or("duel");
                            let info = rp.next().unwrap_or("");
                            let req_id = shared.next_req_id.fetch_add(1, Ordering::Relaxed);
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                reqs.insert(req_id, (id, target_id));
                            }
                            let msg = if info.is_empty() {
                                format!("WREQ {} {} {}", id, req_id, kind)
                            } else {
                                format!("WREQ {} {} {} {}", id, req_id, kind, info)
                            };
                            shared.send_line_to(target_id, &msg);
                        }
                    }
                    "WANS" => {
                        let mut ap = rest.splitn(2, ' ');
                        if let Ok(req_id) = ap.next().unwrap_or("").parse::<u64>() {
                            let ans = ap.next().unwrap_or("0");
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                if let Some((sender_id, _)) = reqs.remove(&req_id) {
                                    shared.send_line_to(sender_id, &format!("WANS {} {}", req_id, ans));
                                }
                            }
                        }
                    }
                    "WCANCEL" => {
                        if let Ok(req_id) = rest.trim().parse::<u64>() {
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                if let Some((sender_id, target_id)) = reqs.remove(&req_id) {
                                    let other = if sender_id == id { target_id } else { sender_id };
                                    shared.send_line_to(other, &format!("WCANCEL {}", req_id));
                                }
                            }
                        }
                    }
                    "WLIST" => {
                        let summary = shared
                            .peers
                            .lock()
                            .map(|p| format!("WLIST {}", p.len()))
                            .unwrap_or_else(|_| "WLIST 0".to_string());
                        shared.send_line_to(id, &summary);
                    }
                    "GET_PACK" => {
                        let sent = shared
                            .game_dir
                            .as_ref()
                            .map(|d| d.join("online.paquete"))
                            .and_then(|p| fs::read(p).ok())
                            .map(|bytes| send_blob(&write_stream, "PACK_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"PACK_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "GET_WORLD" => {
                        let sent = shared
                            .game_dir
                            .as_ref()
                            .map(|d| d.join("data/text/mundo.txt"))
                            .and_then(|p| fs::read(p).ok())
                            .map(|bytes| send_blob(&write_stream, "WORLD_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"WORLD_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "WEND" | "BYE" => break,
                    _ => {
                        // Retransmitir mensajes genéricos (MSG/IN/SUM) dentro de la sala
                        if cmd == "MSG" || cmd == "IN" || cmd == "SUM" {
                            shared.broadcast_room(&joined_room, id, trimmed);
                        }
                    }
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }

    if registered {
        if let Ok(mut peers) = shared.peers.lock() {
            peers.remove(&id);
        }
        shared.broadcast_room(&joined_room, id, &format!("WDEL {}", id));
        shared.push_log(format!("Jugador #{} salió de '{}'.", id, joined_room));
    }
}

fn send_blob(mut stream: &TcpStream, tag: &str, bytes: &[u8]) -> bool {
    let header = format!("{} {}\n", tag, bytes.len());
    stream.write_all(header.as_bytes()).is_ok()
        && stream.write_all(bytes).is_ok()
        && stream.flush().is_ok()
}

fn fetch_one_blob(reader: &mut BufReader<TcpStream>, stream: &mut TcpStream, cmd: &str, ok_tag: &str) -> Result<Option<Vec<u8>>, String> {
    stream
        .write_all(format!("{}\n", cmd).as_bytes())
        .map_err(|e| format!("Error enviando {}: {}", cmd, e))?;
    let _ = stream.flush();

    let mut header = String::new();
    reader
        .read_line(&mut header)
        .map_err(|e| format!("Error leyendo respuesta de {}: {}", cmd, e))?;
    let trimmed = header.trim();
    if let Some(rest) = trimmed.strip_prefix(&format!("{} ", ok_tag)) {
        let len = rest
            .parse::<usize>()
            .map_err(|_| format!("Tamaño inválido para {}: {}", ok_tag, rest))?;
        if len > 64 * 1024 * 1024 {
            return Err("Archivo LAN excede límite de 64 MB.".to_string());
        }
        let mut data = vec![0u8; len];
        reader
            .read_exact(&mut data)
            .map_err(|e| format!("Transferencia incompleta {}: {}", ok_tag, e))?;
        return Ok(Some(data));
    }
    Ok(None)
}

/// Descarga `online.paquete` y `data/text/mundo.txt` directo desde el host de la Sala LAN (sin internet).
pub fn fetch_online_assets_from_lan(server_addr: &str, game_path: &Path) -> Result<String, String> {
    let addr: SocketAddr = server_addr
        .trim()
        .to_socket_addrs()
        .map_err(|e| format!("Dirección LAN inválida '{}': {}", server_addr, e))?
        .next()
        .ok_or_else(|| "Sin dirección IP válida.".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("No se pudo conectar a {}: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    let game_dir = if game_path.is_file() {
        game_path.parent().unwrap_or_else(|| Path::new("."))
    } else {
        game_path
    };

    let mut got = Vec::new();
    if let Some(pack_bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_PACK", "PACK_OK")? {
        crate::saves::atomic_write_file(&game_dir.join("online.paquete"), &pack_bytes)
            .map_err(|e| format!("Error guardando online.paquete: {}", e))?;
        got.push("online.paquete");
    }
    if let Some(world_bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_WORLD", "WORLD_OK")? {
        let txt_dir = game_dir.join("data").join("text");
        let _ = fs::create_dir_all(&txt_dir);
        crate::saves::atomic_write_file(&txt_dir.join("mundo.txt"), &world_bytes)
            .map_err(|e| format!("Error guardando mundo.txt: {}", e))?;
        got.push("mundo.txt");
    }
    let _ = stream.write_all(b"BYE\n");

    if got.is_empty() {
        Ok("El host LAN no tenía online.paquete adicional (conectado igualmente).".to_string())
    } else {
        Ok(format!("Recibido por LAN sin internet: {}.", got.join(" + ")))
    }
}

fn register_peer(shared: &Arc<ServerShared>, id: u64, name: &str, room: &str, stream: &TcpStream) {
    if let Ok(clone) = stream.try_clone() {
        if let Ok(mut peers) = shared.peers.lock() {
            peers.insert(
                id,
                PeerConn {
                    id,
                    name: name.to_string(),
                    room: room.to_string(),
                    last_pos: None,
                    stream: clone,
                },
            );
        }
    }
}

/// Busca salas LAN activas en el mismo Wi-Fi o Hotspot mediante broadcast UDP en puerto 7778.
pub fn discover_lan_rooms(timeout_ms: u64) -> Vec<DiscoveredLanRoom> {
    let mut found = Vec::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return found;
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(80)));
    let _ = sock.send_to(b"RELOADED_LAN_PING", format!("255.255.255.255:{}", LAN_DISCOVERY_PORT));

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 512];
    while Instant::now() < deadline {
        if let Ok((len, src)) = sock.recv_from(&mut buf) {
            let txt = String::from_utf8_lossy(&buf[..len]);
            let parts: Vec<&str> = txt.trim().split('|').collect();
            if parts.len() == 5 && parts[0] == "RELOADED_LAN_OFFER" {
                if let Ok(tcp_port) = parts[1].parse::<u16>() {
                    let addr = format!("{}:{}", src.ip(), tcp_port);
                    if !found.iter().any(|r: &DiscoveredLanRoom| r.addr == addr) {
                        found.push(DiscoveredLanRoom {
                            addr,
                            room: parts[2].to_string(),
                            host_name: parts[3].to_string(),
                            players: parts[4].parse::<usize>().unwrap_or(0),
                        });
                    }
                }
            }
        }
    }
    found
}

/// Lista las IPs IPv4 locales (Wi-Fi / Ethernet / Hotspot `192.168.137.1`) sin abrir consola.
#[cfg(windows)]
pub fn detect_local_ipv4s() -> Vec<LocalIpEntry> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MibIpAddrRow {
        dw_addr: u32,
        dw_index: u32,
        dw_mask: u32,
        dw_bcast_addr: u32,
        dw_reasm_size: u32,
        unused1: u16,
        w_type: u16,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetIpAddrTable(pIpAddrTable: *mut u8, pdwSize: *mut u32, bOrder: i32) -> u32;
    }

    let mut out = Vec::new();
    let mut size: u32 = 0;
    unsafe {
        GetIpAddrTable(std::ptr::null_mut(), &mut size, 0);
        if size == 0 || size > 64 * 1024 {
            return out;
        }
        let mut buf = vec![0u8; size as usize];
        if GetIpAddrTable(buf.as_mut_ptr(), &mut size, 1) != 0 {
            return out;
        }
        let count = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        let row_size = std::mem::size_of::<MibIpAddrRow>();
        for i in 0..count {
            let offset = 4 + i * row_size;
            if offset + row_size > buf.len() {
                break;
            }
            let row = std::ptr::read_unaligned(buf.as_ptr().add(offset) as *const MibIpAddrRow);
            let b = row.dw_addr.to_le_bytes();
            let ip = format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]);
            if ip == "127.0.0.1" || ip == "0.0.0.0" || (b[0] == 169 && b[1] == 254) {
                continue;
            }
            let label = if b[0] == 192 && b[1] == 168 && b[2] == 137 {
                "Hotspot Wi-Fi Windows".to_string()
            } else if (b[0] == 192 && b[1] == 168) || b[0] == 10 || (b[0] == 172 && (16..=31).contains(&b[1])) {
                "Wi-Fi / Red Local".to_string()
            } else {
                "Adaptador / VPN".to_string()
            };
            out.push(LocalIpEntry { ip, label });
        }
    }
    out
}

#[cfg(not(windows))]
pub fn detect_local_ipv4s() -> Vec<LocalIpEntry> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_relay_two_clients_sync_position_and_disconnect() {
        let srv = LanServerHandle::start(0, "mundo".to_string(), "Alex".to_string(), None, false).unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", srv.port).parse().unwrap();

        let mut c1 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c1.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r1 = BufReader::new(c1.try_clone().unwrap());

        c1.write_all(b"WJOIN mundo Alex\nWTID 12345\nWTSPR 2\nWVER 8\nWBUILD 20261109\n").unwrap();
        let mut ack1 = String::new();
        r1.read_line(&mut ack1).unwrap();
        assert_eq!(ack1.trim(), "WOK 1");

        let mut c2 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r2 = BufReader::new(c2.try_clone().unwrap());

        c2.write_all(b"WJOIN mundo Novia\n").unwrap();
        let mut ack2 = String::new();
        r2.read_line(&mut ack2).unwrap();
        assert_eq!(ack2.trim(), "WOK 2");

        // Jugador 1 envía posición y Jugador 2 la recibe como WP
        c1.write_all(b"WPOS mundo 120 240 idle\n").unwrap();
        let mut wp_line = String::new();
        r2.read_line(&mut wp_line).unwrap();
        assert_eq!(wp_line.trim(), "WP 1 mundo 120 240 Alex idle");

        // Al salir Jugador 1, Jugador 2 recibe WDEL 1
        c1.write_all(b"WEND\n").unwrap();
        drop(c1);
        let mut wdel_line = String::new();
        r2.read_line(&mut wdel_line).unwrap();
        assert_eq!(wdel_line.trim(), "WDEL 1");
    }

    #[test]
    fn lan_server_transfers_pack_and_world_to_client() {
        let base = std::env::temp_dir().join("reloaded_lan_pack_test");
        let host_dir = base.join("host");
        let client_dir = base.join("client");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(host_dir.join("data/text")).unwrap();
        fs::create_dir_all(&client_dir).unwrap();

        fs::write(host_dir.join("online.paquete"), b"FAKE_PAQUETE_12345").unwrap();
        fs::write(host_dir.join("data/text/mundo.txt"), b"mundo=1").unwrap();

        let srv = LanServerHandle::start(0, "mundo".to_string(), "Alex".to_string(), Some(host_dir), false).unwrap();
        let msg = fetch_online_assets_from_lan(&format!("127.0.0.1:{}", srv.port), &client_dir).unwrap();
        assert!(msg.contains("online.paquete"));
        assert_eq!(fs::read(client_dir.join("online.paquete")).unwrap(), b"FAKE_PAQUETE_12345");
        assert_eq!(fs::read(client_dir.join("data/text/mundo.txt")).unwrap(), b"mundo=1");

        let _ = fs::remove_dir_all(&base);
    }
}

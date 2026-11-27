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
const MAX_TCP_LINE_BYTES: usize = 4096;
const MAX_LAN_ZIP_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
const MAX_LAN_ZIP_TOTAL_BYTES: u64 = 96 * 1024 * 1024;
const PENDING_REQ_TTL: Duration = Duration::from_secs(120);

fn read_bounded_line(
    reader: &mut BufReader<TcpStream>,
    out: &mut String,
    max_bytes: usize,
) -> std::io::Result<usize> {
    out.clear();
    let mut raw = Vec::with_capacity(256);
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        if let Some(nl_pos) = buf.iter().position(|&b| b == b'\n') {
            let take = nl_pos + 1;
            if raw.len() + take > max_bytes {
                reader.consume(take);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Línea LAN excede límite permitido",
                ));
            }
            raw.extend_from_slice(&buf[..take]);
            reader.consume(take);
            break;
        } else {
            let len = buf.len();
            if raw.len() + len > max_bytes {
                reader.consume(len);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Línea LAN excede límite permitido",
                ));
            }
            raw.extend_from_slice(buf);
            reader.consume(len);
        }
    }
    let read_len = raw.len();
    *out = String::from_utf8_lossy(&raw).into_owned();
    Ok(read_len)
}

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
    host_name: Mutex<String>,
    default_room: Mutex<String>,
    game_dir: Option<PathBuf>,
    bin_dir: Option<PathBuf>,
    peers: Mutex<HashMap<u64, PeerConn>>,
    /// Maps (requester_id, target_id) and inverse notifications for WCANCEL.
    pending_reqs: Mutex<HashMap<(u64, u64), Instant>>,
    share_coop_save: AtomicBool,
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
        let mut dropped_room = None;
        if let Ok(mut peers) = self.peers.lock() {
            if let Some(peer) = peers.get_mut(&target_id) {
                let ok = peer.stream.write_all(line.as_bytes()).is_ok()
                    && peer.stream.write_all(b"\n").is_ok()
                    && peer.stream.flush().is_ok();
                if !ok {
                    if let Some(dead) = peers.remove(&target_id) {
                        dropped_room = Some((dead.id, dead.room));
                    }
                }
            }
        }
        if let Some((dead_id, room)) = dropped_room {
            self.push_log(format!("Cliente #{} desconectado por corte de red.", dead_id));
            self.broadcast_room(&room, dead_id, &format!("WDEL {}", dead_id));
        }
    }

    fn broadcast_room(&self, room: &str, exclude_id: u64, line: &str) {
        let mut dead: Vec<(u64, String)> = Vec::new();
        if let Ok(mut peers) = self.peers.lock() {
            for (&id, peer) in peers.iter_mut() {
                if id != exclude_id && peer.room == room {
                    let ok = peer.stream.write_all(line.as_bytes()).is_ok()
                        && peer.stream.write_all(b"\n").is_ok()
                        && peer.stream.flush().is_ok();
                    if !ok {
                        dead.push((id, peer.room.clone()));
                    }
                }
            }
            for (dead_id, _) in &dead {
                peers.remove(dead_id);
            }
        }
        for (dead_id, dead_room) in dead {
            self.push_log(format!("Cliente #{} limpiado tras micro-corte LAN.", dead_id));
            self.broadcast_room(&dead_room, dead_id, &format!("WDEL {}", dead_id));
        }
    }
}

pub struct LanServerHandle {
    pub port: u16,
    shared: Arc<ServerShared>,
    tcp_thread: Mutex<Option<thread::JoinHandle<()>>>,
    udp_thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl LanServerHandle {
    /// Inicia el servidor Relay LAN en `0.0.0.0:<port>` (o `127.0.0.1:0` en tests si `port == 0`).
    pub fn start(
        port: u16,
        room: String,
        host_name: String,
        game_dir: Option<PathBuf>,
        bin_dir: Option<PathBuf>,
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

        let normalized_room = if room.trim().is_empty() {
            "mundo".to_string()
        } else {
            room.trim().to_string()
        };

        let shared = Arc::new(ServerShared {
            running: AtomicBool::new(true),
            next_id: AtomicU64::new(1),
            host_name: Mutex::new(host_name),
            default_room: Mutex::new(normalized_room.clone()),
            game_dir,
            bin_dir,
            peers: Mutex::new(HashMap::new()),
            pending_reqs: Mutex::new(HashMap::new()),
            share_coop_save: AtomicBool::new(false),
            logs: Mutex::new(VecDeque::new()),
        });
        shared.push_log(format!(
            "Sala LAN '{}' escuchando en TCP :{} (protocolo ROZ/Zibelan exacto).",
            normalized_room, actual_port
        ));

        // Hilo TCP principal
        let shared_tcp = Arc::clone(&shared);
        let tcp_handle = thread::spawn(move || {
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
        let udp_handle = if enable_udp {
            let shared_udp = Arc::clone(&shared);
            Some(thread::spawn(move || {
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
            }))
        } else {
            None
        };

        Ok(Self {
            port: actual_port,
            shared,
            tcp_thread: Mutex::new(Some(tcp_handle)),
            udp_thread: Mutex::new(udp_handle),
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
        if let Ok(mut reqs) = self.shared.pending_reqs.lock() {
            reqs.clear();
        }
        if let Ok(mut g) = self.tcp_thread.lock() {
            if let Some(h) = g.take() {
                let _ = h.join();
            }
        }
        if let Ok(mut g) = self.udp_thread.lock() {
            if let Some(h) = g.take() {
                let _ = h.join();
            }
        }
        self.shared.push_log("Sala LAN detenida.");
    }

    pub fn set_share_coop_save(&self, enabled: bool) {
        self.shared.share_coop_save.store(enabled, Ordering::Relaxed);
        self.shared.push_log(if enabled {
            "Compartir partida co-op LAN: ACTIVADO (opt-in)."
        } else {
            "Compartir partida co-op LAN: DESACTIVADO."
        });
    }

    pub fn share_coop_save(&self) -> bool {
        self.shared.share_coop_save.load(Ordering::Relaxed)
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

fn format_wp(id: u64, map_room: &str, x: &str, y: &str, state: &str, name: &str) -> String {
    let st = if state.trim().is_empty() { "-" } else { state.trim() };
    format!("WP {} {} {} {} {} {}", id, map_room, x, y, st, name)
}

fn collect_room_positions(shared: &ServerShared, lobby_room: &str, exclude_id: u64) -> Vec<String> {
    shared
        .peers
        .lock()
        .map(|peers| {
            peers
                .iter()
                .filter(|(&pid, p)| pid != exclude_id && p.room == lobby_room)
                .filter_map(|(&pid, p)| {
                    p.last_pos
                        .as_ref()
                        .map(|(r, x, y, st)| format_wp(pid, r, x, y, st, &p.name))
                })
                .collect()
        })
        .unwrap_or_default()
}

const ALLOWED_LAN_DLLS: &[&str] = &[
    "libEGL.dll",
    "libGLESv2.dll",
    "d3dcompiler_47.dll",
    "libz.dll",
    "rosynch7.dll",
];

fn resolve_shared_bin_file(shared: &ServerShared, file_name: &str) -> Option<PathBuf> {
    if let Some(ref bdir) = shared.bin_dir {
        let p = bdir.join(file_name);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(ref gdir) = shared.game_dir {
        let p = gdir.join("bin").join(file_name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn handle_client(shared: Arc<ServerShared>, id: u64, stream: TcpStream, addr: SocketAddr) {
    let Ok(write_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut joined_room = shared
        .default_room
        .lock()
        .map(|r| r.clone())
        .unwrap_or_else(|_| String::from("mundo"));
    let mut registered = false;
    let mut line = String::new();

    while shared.running.load(Ordering::Relaxed) {
        line.clear();
        match read_bounded_line(&mut reader, &mut line, MAX_TCP_LINE_BYTES) {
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
                        let name = if rest.trim().is_empty() { "Jugador" } else { rest.trim() };
                        register_peer(&shared, id, name, &joined_room, &write_stream);
                        registered = true;
                        shared.send_line_to(id, &format!("WELCOME {}", id));
                    }
                    // Wire spec roz.rs: `WJOIN <name>` (un solo argumento de texto)
                    "WJOIN" | "JOIN" => {
                        let name = if rest.trim().is_empty() {
                            "Jugador".to_string()
                        } else {
                            rest.trim().to_string()
                        };
                        let room = shared
                            .default_room
                            .lock()
                            .map(|r| r.clone())
                            .unwrap_or_else(|_| String::from("mundo"));
                        joined_room = room.clone();
                        register_peer(&shared, id, &name, &room, &write_stream);
                        registered = true;

                        shared.send_line_to(id, &format!("WOK {}", id));
                        shared.push_log(format!("{} (#{}) conectado desde {} [{}]", name, id, addr.ip(), room));

                        for wp in collect_room_positions(&shared, &room, id) {
                            shared.send_line_to(id, &wp);
                        }
                    }
                    "WSYNC" => {
                        for wp in collect_room_positions(&shared, &joined_room, id) {
                            shared.send_line_to(id, &wp);
                        }
                    }
                    // Wire spec roz.rs: `WPOS <room> <x> <y> [state]` -> broadcast `WP <id> <room> <x> <y> <state> <name>`
                    "WPOS" => {
                        let mut wp = rest.splitn(4, ' ');
                        let rm = wp.next().unwrap_or("0").to_string();
                        let x = wp.next().unwrap_or("0").to_string();
                        let y = wp.next().unwrap_or("0").to_string();
                        let st_raw = wp.next().unwrap_or("-");
                        let st = if st_raw.trim().is_empty() { "-" } else { st_raw.trim() }.to_string();

                        let mut sender_name = String::from("Jugador");
                        if let Ok(mut peers) = shared.peers.lock() {
                            if let Some(p) = peers.get_mut(&id) {
                                sender_name = p.name.clone();
                                p.last_pos = Some((rm.clone(), x.clone(), y.clone(), st.clone()));
                            }
                        }
                        let out = format_wp(id, &rm, &x, &y, &st, &sender_name);
                        shared.broadcast_room(&joined_room, id, &out);
                    }
                    "WSAY" => {
                        shared.broadcast_room(&joined_room, id, &format!("WSAY {} {}", id, rest));
                        shared.push_log(format!("[{}] #{}: {}", joined_room, id, rest));
                    }
                    // Wire spec roz.rs: `WREQ <target> <kind> <info>` -> `WREQ <sender_id> <kind> <info>`
                    "WREQ" => {
                        let mut rp = rest.splitn(3, ' ');
                        if let Ok(target_id) = rp.next().unwrap_or("").parse::<u64>() {
                            let kind = rp.next().unwrap_or("duel");
                            let info = rp.next().unwrap_or("");
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                reqs.retain(|_, ts| ts.elapsed() < PENDING_REQ_TTL);
                                reqs.insert((id, target_id), Instant::now());
                            }
                            let msg = if info.is_empty() {
                                format!("WREQ {} {}", id, kind)
                            } else {
                                format!("WREQ {} {} {}", id, kind, info)
                            };
                            shared.send_line_to(target_id, &msg);
                        }
                    }
                    // Wire spec roz.rs: `WANS <sender_id> <answer>` -> envía `WANS <responder_id> <answer>` al emisor
                    "WANS" => {
                        let mut ap = rest.splitn(2, ' ');
                        if let Ok(target_or_sender) = ap.next().unwrap_or("").parse::<u64>() {
                            let ans = ap.next().unwrap_or("0").trim();
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                reqs.remove(&(target_or_sender, id));
                                reqs.remove(&(id, target_or_sender));
                            }
                            shared.send_line_to(target_or_sender, &format!("WANS {} {}", id, ans));
                        }
                    }
                    "WCANCEL" => {
                        if let Ok(target_id) = rest.trim().parse::<u64>() {
                            if let Ok(mut reqs) = shared.pending_reqs.lock() {
                                reqs.remove(&(id, target_id));
                                reqs.remove(&(target_id, id));
                            }
                            shared.send_line_to(target_id, &format!("WCANCEL {}", id));
                        } else if let Ok(mut reqs) = shared.pending_reqs.lock() {
                            let matched: Vec<(u64, u64)> = reqs
                                .keys()
                                .copied()
                                .filter(|&(s, t)| s == id || t == id)
                                .collect();
                            for k in matched {
                                reqs.remove(&k);
                                let other = if k.0 == id { k.1 } else { k.0 };
                                shared.send_line_to(other, &format!("WCANCEL {}", id));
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
                    "GET_SFX" => {
                        let sent = shared
                            .game_dir
                            .as_ref()
                            .map(|d| d.join("musica.sf2"))
                            .and_then(|p| fs::read(p).ok())
                            .map(|bytes| send_blob(&write_stream, "SFX_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"SFX_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "GET_ENGINE" => {
                        let sent = resolve_shared_bin_file(&shared, "gm8emulator-online.exe")
                            .and_then(|p| fs::read(p).ok())
                            .map(|bytes| send_blob(&write_stream, "ENGINE_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"ENGINE_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "GET_DLL" => {
                        let dll_name = rest.trim();
                        let sent = ALLOWED_LAN_DLLS
                            .iter()
                            .find(|&&allowed| allowed.eq_ignore_ascii_case(dll_name))
                            .and_then(|&canonical| resolve_shared_bin_file(&shared, canonical))
                            .and_then(|p| fs::read(p).ok())
                            .map(|bytes| send_blob(&write_stream, "DLL_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"DLL_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "GET_MODS_ZIP" => {
                        let sent = shared
                            .game_dir
                            .as_ref()
                            .and_then(|d| build_mods_zip_bytes(&d.join("mods")))
                            .map(|bytes| send_blob(&write_stream, "MODS_OK", &bytes))
                            .unwrap_or(false);
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"MODS_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "GET_COOP_SAVE" => {
                        let sent = if shared.share_coop_save.load(Ordering::Relaxed) {
                            shared
                                .game_dir
                                .as_ref()
                                .and_then(|d| build_coop_save_zip_bytes(d))
                                .map(|bytes| send_blob(&write_stream, "COOP_SAVE_OK", &bytes))
                                .unwrap_or(false)
                        } else {
                            false
                        };
                        if !sent {
                            let mut w = &write_stream;
                            let _ = w.write_all(b"COOP_SAVE_MISSING\n");
                            let _ = w.flush();
                        }
                    }
                    "WEND" | "BYE" => break,
                    _ => {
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

    if let Ok(mut reqs) = shared.pending_reqs.lock() {
        reqs.retain(|&(s, t), ts| s != id && t != id && ts.elapsed() < PENDING_REQ_TTL);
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

/// Descarga `online.paquete`, `data/text/mundo.txt`, `musica.sf2`, `gm8emulator-online.exe`
/// y las DLLs ANGLE disponibles directo desde el host de la Sala LAN (sin internet).
pub fn fetch_online_assets_from_lan(
    server_addr: &str,
    game_path: &Path,
    bin_dir: &Path,
) -> Result<String, String> {
    let addr: SocketAddr = server_addr
        .trim()
        .to_socket_addrs()
        .map_err(|e| format!("Dirección LAN inválida '{}': {}", server_addr, e))?
        .next()
        .ok_or_else(|| "Sin dirección IP válida.".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("No se pudo conectar a {}: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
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
    if !game_dir.join("musica.sf2").is_file() {
        if let Some(sfx_bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_SFX", "SFX_OK")? {
            crate::saves::atomic_write_file(&game_dir.join("musica.sf2"), &sfx_bytes)
                .map_err(|e| format!("Error guardando musica.sf2: {}", e))?;
            got.push("musica.sf2");
        }
    }
    let online_exe = bin_dir.join("gm8emulator-online.exe");
    if !online_exe.is_file() {
        if let Some(eng_bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_ENGINE", "ENGINE_OK")? {
            let _ = fs::create_dir_all(bin_dir);
            crate::saves::atomic_write_file(&online_exe, &eng_bytes)
                .map_err(|e| format!("Error guardando gm8emulator-online.exe: {}", e))?;
            got.push("gm8emulator-online.exe");
        }
    }
    for &dll in ALLOWED_LAN_DLLS {
        let dst = bin_dir.join(dll);
        if !dst.is_file() {
            if let Some(dll_bytes) =
                fetch_one_blob(&mut reader, &mut stream, &format!("GET_DLL {}", dll), "DLL_OK")?
            {
                let _ = fs::create_dir_all(bin_dir);
                crate::saves::atomic_write_file(&dst, &dll_bytes)
                    .map_err(|e| format!("Error guardando {}: {}", dll, e))?;
            }
        }
    }
    let _ = stream.write_all(b"BYE\n");

    if got.is_empty() {
        Ok("El host LAN no tenía archivos adicionales (conectado igualmente).".to_string())
    } else {
        Ok(format!("Recibido por LAN sin internet: {}.", got.join(" + ")))
    }
}

fn build_mods_zip_bytes(mods_dir: &Path) -> Option<Vec<u8>> {
    if !mods_dir.is_dir() {
        return None;
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut stack = vec![mods_dir.to_path_buf()];
    let mut total_bytes = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(mods_dir), fs::read(&p)) {
                    total_bytes = total_bytes.saturating_add(bytes.len());
                    if total_bytes > 24 * 1024 * 1024 {
                        return None;
                    }
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    files.push((rel_str, bytes));
                }
            }
        }
    }
    if files.is_empty() {
        return None;
    }
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (rel, bytes) in files {
            zip.start_file(rel, opts).ok()?;
            zip.write_all(&bytes).ok()?;
        }
        zip.finish().ok()?;
    }
    Some(cursor.into_inner())
}

fn build_coop_save_zip_bytes(game_dir: &Path) -> Option<Vec<u8>> {
    let saves = crate::saves::SaveManager::scan_saves(game_dir);
    let newest = saves.into_iter().max_by_key(|s| s.last_modified)?;
    let sav_bytes = fs::read(&newest.path).ok()?;
    let rel_sav = newest
        .path
        .strip_prefix(game_dir)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");

    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(&rel_sav, opts).ok()?;
        zip.write_all(&sav_bytes).ok()?;
        let nfo = game_dir.join("data").join("partidas").join(format!("reloaded{}.nfo", newest.slot));
        if nfo.is_file() {
            if let Ok(nfo_bytes) = fs::read(&nfo) {
                let rel_nfo = format!("data/partidas/reloaded{}.nfo", newest.slot);
                zip.start_file(rel_nfo, opts).ok()?;
                zip.write_all(&nfo_bytes).ok()?;
            }
        }
        zip.finish().ok()?;
    }
    Some(cursor.into_inner())
}

/// Descarga e instala la carpeta `/mods` compartida por el host LAN.
pub fn sync_mods_from_lan(server_addr: &str, game_path: &Path) -> Result<String, String> {
    let addr: SocketAddr = server_addr
        .trim()
        .to_socket_addrs()
        .map_err(|e| format!("Dirección LAN inválida '{}': {}", server_addr, e))?
        .next()
        .ok_or_else(|| "Sin dirección IP válida.".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("No se pudo conectar a {}: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    let game_dir = if game_path.is_file() {
        game_path.parent().unwrap_or_else(|| Path::new("."))
    } else {
        game_path
    };

    let Some(bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_MODS_ZIP", "MODS_OK")? else {
        let _ = stream.write_all(b"BYE\n");
        return Err("El host LAN no tiene mods personalizados en /mods.".to_string());
    };
    let _ = stream.write_all(b"BYE\n");

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("ZIP de mods inválido: {}", e))?;
    let mods_root = game_dir.join("mods");
    let _ = fs::create_dir_all(&mods_root);
    let mut count = 0usize;
    let mut total_bytes: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out = crate::importer::safe_join_confined(&mods_root, &rel.to_string_lossy())?;
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out);
        } else {
            if entry.size() > MAX_LAN_ZIP_ENTRY_BYTES {
                return Err(format!("Archivo LAN '{}' supera límite de {} MB.", rel.display(), MAX_LAN_ZIP_ENTRY_BYTES / (1024 * 1024)));
            }
            total_bytes = total_bytes.saturating_add(entry.size());
            if total_bytes > MAX_LAN_ZIP_TOTAL_BYTES {
                return Err("El paquete de mods LAN supera el tamaño máximo seguro (96 MB).".to_string());
            }
            if let Some(parent) = out.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut buf = Vec::new();
            let mut limited = entry.take(MAX_LAN_ZIP_ENTRY_BYTES + 1);
            limited.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            if (buf.len() as u64) > MAX_LAN_ZIP_ENTRY_BYTES {
                return Err("Entrada de mods LAN excede tamaño permitido.".to_string());
            }
            crate::saves::atomic_write_file(&out, &buf).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(format!("{} archivo(s) de mods sincronizados por LAN.", count))
}

/// Descarga la partida co-op más reciente del host LAN (solo si el host activó el permiso).
pub fn fetch_coop_save_from_lan(
    server_addr: &str,
    game_path: &Path,
    backups_dir: &Path,
) -> Result<String, String> {
    let addr: SocketAddr = server_addr
        .trim()
        .to_socket_addrs()
        .map_err(|e| format!("Dirección LAN inválida '{}': {}", server_addr, e))?
        .next()
        .ok_or_else(|| "Sin dirección IP válida.".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("No se pudo conectar a {}: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    let game_dir = if game_path.is_file() {
        game_path.parent().unwrap_or_else(|| Path::new("."))
    } else {
        game_path
    };

    let Some(bytes) = fetch_one_blob(&mut reader, &mut stream, "GET_COOP_SAVE", "COOP_SAVE_OK")? else {
        let _ = stream.write_all(b"BYE\n");
        return Err("El host LAN no ha activado compartir partida co-op o no tiene partidas.".to_string());
    };
    let _ = stream.write_all(b"BYE\n");

    let _ = crate::saves::SaveManager::backup_all_active_saves(game_dir, backups_dir);

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("ZIP co-op inválido: {}", e))?;
    let mut written = Vec::new();
    let mut total_bytes: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        if entry.size() > MAX_LAN_ZIP_ENTRY_BYTES {
            return Err(format!("Archivo co-op '{}' excede tamaño seguro.", rel.display()));
        }
        total_bytes = total_bytes.saturating_add(entry.size());
        if total_bytes > MAX_LAN_ZIP_TOTAL_BYTES {
            return Err("Paquete de partida co-op LAN supera el límite permitido.".to_string());
        }
        let out = crate::importer::safe_join_confined(game_dir, &rel.to_string_lossy())?;
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut buf = Vec::new();
        let mut limited = entry.take(MAX_LAN_ZIP_ENTRY_BYTES + 1);
        limited.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if (buf.len() as u64) > MAX_LAN_ZIP_ENTRY_BYTES {
            return Err("Entrada co-op LAN excede límite permitido.".to_string());
        }
        crate::saves::atomic_write_file(&out, &buf).map_err(|e| e.to_string())?;
        written.push(rel.to_string_lossy().to_string());
    }
    Ok(format!("Partida co-op recibida (backup previo creado): {}.", written.join(", ")))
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
        if buf.len() < 4 {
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
    use reloaded_cleanroom::roz::{
        encode_current_world_handshake, parse_server_line, ClientCommand, SelfPosition, ServerEvent,
        StateBlob,
    };

    #[test]
    fn lan_relay_matches_roz_wire_protocol_and_validates_with_cleanroom() {
        let srv = LanServerHandle::start(0, "sala_casa".to_string(), "Alex".to_string(), None, None, false)
            .unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", srv.port).parse().unwrap();

        let mut c1 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c1.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r1 = BufReader::new(c1.try_clone().unwrap());

        for frame in encode_current_world_handshake(b"Alex", b"12345", Some(b"2")).unwrap() {
            c1.write_all(&frame).unwrap();
        }
        let mut ack1 = String::new();
        r1.read_line(&mut ack1).unwrap();
        assert_eq!(
            parse_server_line(ack1.trim_end().as_bytes()).unwrap(),
            Some(ServerEvent::Ok { id: 1 })
        );

        let mut c2 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r2 = BufReader::new(c2.try_clone().unwrap());

        c2.write_all(&ClientCommand::Join { name: b"Novia".to_vec() }.encode().unwrap())
            .unwrap();
        let mut ack2 = String::new();
        r2.read_line(&mut ack2).unwrap();
        assert_eq!(
            parse_server_line(ack2.trim_end().as_bytes()).unwrap(),
            Some(ServerEvent::Ok { id: 2 })
        );
        std::thread::sleep(Duration::from_millis(25));

        // Jugador 1 envía WPOS y Jugador 2 recibe WP válido según reloaded_cleanroom::roz
        let pos_cmd = ClientCommand::Position(SelfPosition {
            room: 42,
            x: 120,
            y: 240,
            state: StateBlob::parse(b"S,100,0,0,0,1,1").unwrap(),
        })
        .encode()
        .unwrap();
        c1.write_all(&pos_cmd).unwrap();

        let mut wp_line = String::new();
        r2.read_line(&mut wp_line).unwrap();
        let ev = parse_server_line(wp_line.trim_end().as_bytes())
            .unwrap()
            .expect("WP parsed");
        match ev {
            ServerEvent::Position(pos) => {
                assert_eq!(pos.id, 1);
                assert_eq!(pos.room, 42);
                assert_eq!(pos.x, 120);
                assert_eq!(pos.y, 240);
                assert_eq!(pos.state.as_bytes(), b"S,100,0,0,0,1,1");
                assert_eq!(pos.name, b"Alex");
            }
            other => panic!("Evento inesperado: {:?}", other),
        }

        // Retransmisión WREQ / WANS exacta roz.rs
        c1.write_all(
            &ClientCommand::Request {
                target: 2,
                kind: b"battle".to_vec(),
                info: b"0".to_vec(),
            }
            .encode()
            .unwrap(),
        )
        .unwrap();
        let mut req_line = String::new();
        r2.read_line(&mut req_line).unwrap();
        assert_eq!(
            parse_server_line(req_line.trim_end().as_bytes()).unwrap(),
            Some(ServerEvent::Request {
                id: 1,
                kind: b"battle".to_vec(),
                info: b"0".to_vec(),
            })
        );

        c2.write_all(&ClientCommand::Answer { request: 1, answer: 1 }.encode().unwrap())
            .unwrap();
        let mut ans_line = String::new();
        r1.read_line(&mut ans_line).unwrap();
        assert_eq!(
            parse_server_line(ans_line.trim_end().as_bytes()).unwrap(),
            Some(ServerEvent::Answer { id: 2, answer: 1 })
        );

        // WPOS sin state convierte a `-` válido para roz.rs StateBlob
        c2.write_all(
            &ClientCommand::Position(SelfPosition {
                room: 42,
                x: 300,
                y: 400,
                state: StateBlob::parse(b"-").unwrap(),
            })
            .encode()
            .unwrap(),
        )
        .unwrap();
        let mut wp_empty_state = String::new();
        r1.read_line(&mut wp_empty_state).unwrap();
        match parse_server_line(wp_empty_state.trim_end().as_bytes()).unwrap() {
            Some(ServerEvent::Position(pos)) => {
                assert_eq!(pos.id, 2);
                assert!(pos.state.is_none());
                assert_eq!(pos.name, b"Novia");
            }
            other => panic!("WP sin state inesperado: {:?}", other),
        }

        // Al salir Jugador 1, Jugador 2 recibe WDEL 1 válido
        c1.write_all(&ClientCommand::End.encode().unwrap()).unwrap();
        drop(c1);
        let mut wdel_line = String::new();
        r2.read_line(&mut wdel_line).unwrap();
        assert_eq!(
            parse_server_line(wdel_line.trim_end().as_bytes()).unwrap(),
            Some(ServerEvent::Delete { id: 1 })
        );
    }

    #[test]
    fn lan_server_transfers_pack_world_and_engine_to_client() {
        let base = std::env::temp_dir().join("reloaded_lan_pack_test_v08");
        let host_game = base.join("host_game");
        let host_bin = base.join("host_bin");
        let client_game = base.join("client_game");
        let client_bin = base.join("client_bin");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(host_game.join("data/text")).unwrap();
        fs::create_dir_all(&host_bin).unwrap();
        fs::create_dir_all(&client_game).unwrap();

        fs::write(host_game.join("online.paquete"), b"FAKE_PAQUETE_12345").unwrap();
        fs::write(host_game.join("data/text/mundo.txt"), b"mundo=1").unwrap();
        fs::write(host_game.join("musica.sf2"), b"FAKE_SF2").unwrap();
        fs::write(host_bin.join("gm8emulator-online.exe"), b"MZ_ONLINE_EXE").unwrap();
        fs::write(host_bin.join("libEGL.dll"), b"FAKE_EGL").unwrap();

        let srv = LanServerHandle::start(
            0,
            "mundo".to_string(),
            "Alex".to_string(),
            Some(host_game),
            Some(host_bin),
            false,
        )
        .unwrap();
        let msg = fetch_online_assets_from_lan(
            &format!("127.0.0.1:{}", srv.port),
            &client_game,
            &client_bin,
        )
        .unwrap();
        assert!(msg.contains("online.paquete"));
        assert!(msg.contains("gm8emulator-online.exe"));
        assert_eq!(fs::read(client_game.join("online.paquete")).unwrap(), b"FAKE_PAQUETE_12345");
        assert_eq!(fs::read(client_game.join("data/text/mundo.txt")).unwrap(), b"mundo=1");
        assert_eq!(fs::read(client_game.join("musica.sf2")).unwrap(), b"FAKE_SF2");
        assert_eq!(fs::read(client_bin.join("gm8emulator-online.exe")).unwrap(), b"MZ_ONLINE_EXE");
        assert_eq!(fs::read(client_bin.join("libEGL.dll")).unwrap(), b"FAKE_EGL");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn lan_server_shares_mods_and_opt_in_coop_save_only_when_enabled() {
        let base = std::env::temp_dir().join("reloaded_lan_mods_coop_test");
        let host_game = base.join("host_game");
        let client_game = base.join("client_game");
        let client_backups = base.join("client_backups");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(host_game.join("mods/mi_mod")).unwrap();
        fs::create_dir_all(host_game.join("data/partidas")).unwrap();
        fs::create_dir_all(&client_game).unwrap();
        fs::create_dir_all(&client_backups).unwrap();

        fs::write(host_game.join("mods/mi_mod/mod.ini"), b"[mod]\nname=Test\n").unwrap();
        fs::write(host_game.join("Partida2.sav"), b"COOP_SAVE_DATA").unwrap();
        fs::write(host_game.join("data/partidas/reloaded2.nfo"), b"Ash\n10\n5\nVilla\n0\n01:00\n20261127\n").unwrap();

        let srv = LanServerHandle::start(
            0,
            "casa".to_string(),
            "Alex".to_string(),
            Some(host_game),
            None,
            false,
        )
        .unwrap();
        let addr = format!("127.0.0.1:{}", srv.port);

        // Mods se transfieren sin internet
        let mod_msg = sync_mods_from_lan(&addr, &client_game).unwrap();
        assert!(mod_msg.contains("1"));
        assert!(client_game.join("mods/mi_mod/mod.ini").is_file());

        // Por defecto, compartir partida co-op está desactivado
        assert!(fetch_coop_save_from_lan(&addr, &client_game, &client_backups).is_err());

        // Activando opt-in explícito permite recibir el save y crea .nfo
        srv.set_share_coop_save(true);
        let save_msg = fetch_coop_save_from_lan(&addr, &client_game, &client_backups).unwrap();
        assert!(save_msg.contains("Partida2.sav"));
        assert_eq!(fs::read(client_game.join("Partida2.sav")).unwrap(), b"COOP_SAVE_DATA");
        assert!(client_game.join("data/partidas/reloaded2.nfo").is_file());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn lan_relay_wsync_resends_existing_peer_positions() {
        let srv = LanServerHandle::start(0, "wifi".to_string(), "Alex".to_string(), None, None, false)
            .unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", srv.port).parse().unwrap();

        let mut c1 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c1.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r1 = BufReader::new(c1.try_clone().unwrap());
        c1.write_all(&ClientCommand::Join { name: b"Alex".to_vec() }.encode().unwrap())
            .unwrap();
        let mut line = String::new();
        r1.read_line(&mut line).unwrap();
        assert_eq!(parse_server_line(line.trim_end().as_bytes()).unwrap(), Some(ServerEvent::Ok { id: 1 }));

        c1.write_all(
            &ClientCommand::Position(SelfPosition {
                room: 18,
                x: 64,
                y: 96,
                state: StateBlob::parse(b"-").unwrap(),
            })
            .encode()
            .unwrap(),
        )
        .unwrap();

        // Cliente 2 entra después y solicita WSYNC (re-sync tras micro-corte o cambio de mapa)
        let mut c2 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut r2 = BufReader::new(c2.try_clone().unwrap());
        c2.write_all(&ClientCommand::Join { name: b"Novia".to_vec() }.encode().unwrap())
            .unwrap();
        let mut ack2 = String::new();
        r2.read_line(&mut ack2).unwrap();
        assert_eq!(parse_server_line(ack2.trim_end().as_bytes()).unwrap(), Some(ServerEvent::Ok { id: 2 }));

        // Posición enviada al entrar
        let mut wp1 = String::new();
        r2.read_line(&mut wp1).unwrap();
        assert!(matches!(parse_server_line(wp1.trim_end().as_bytes()).unwrap(), Some(ServerEvent::Position(_))));

        // Re-solicitar con WSYNC devuelve la posición vigente
        c2.write_all(&ClientCommand::Sync.encode().unwrap()).unwrap();
        let mut wp2 = String::new();
        r2.read_line(&mut wp2).unwrap();
        match parse_server_line(wp2.trim_end().as_bytes()).unwrap() {
            Some(ServerEvent::Position(pos)) => {
                assert_eq!(pos.id, 1);
                assert_eq!(pos.room, 18);
                assert_eq!(pos.x, 64);
                assert_eq!(pos.y, 96);
            }
            other => panic!("WSYNC no devolvió WP esperado: {:?}", other),
        }
    }

    #[test]
    fn bounded_tcp_line_reader_rejects_oversized_lines() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let jh = thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            let _ = s.write_all(b"OK_LINE\n");
            let big = vec![b'A'; MAX_TCP_LINE_BYTES + 64];
            let _ = s.write_all(&big);
            let _ = s.write_all(b"\n");
        });
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        assert!(read_bounded_line(&mut reader, &mut line, MAX_TCP_LINE_BYTES).unwrap() > 0);
        assert_eq!(line.trim(), "OK_LINE");
        assert!(read_bounded_line(&mut reader, &mut line, MAX_TCP_LINE_BYTES).is_err());
        let _ = jh.join();
    }
}

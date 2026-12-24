//! Mise en réseau local (V2) : découverte mDNS/DNS-SD, état HTTP, présence et classement.
//!
//! Le runtime est câblé au cycle de vie dans `main.rs`, sans modification de l'IHM :
//! la V1 est encore en cours de développement et ce module évite tout conflit sur l'UI.
//! Aucune nouvelle dépendance : std, serde, serde_json et rand sont déjà présents,
//! donc Cargo.toml et Cargo.lock restent inchangés.

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::core::SharedState;

pub const SERVICE_TYPE: &str = "_iwd-strike._tcp.local.";
pub const PROTOCOL_VERSION: u16 = 1;
pub const MDNS_PORT: u16 = 5353;
pub const MDNS_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
pub const POLL_INTERVAL_PANEL_CLOSED: Duration = Duration::from_secs(1);
pub const POLL_INTERVAL_PANEL_OPEN: Duration = Duration::from_millis(500);
pub const MAX_MISSED_POLLS: u32 = 3;
pub const HTTP_TIMEOUT: Duration = Duration::from_millis(800);
pub const CONFIG_FILE_NAME: &str = "network.json";
pub const ANNOUNCE_TTL: u32 = 120;
pub const FIRST_LAUNCH_LISTEN: Duration = Duration::from_secs(2);
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(30);
const MULTICAST_QUERY_INTERVAL: Duration = Duration::from_secs(5);
const FALLBACK_QUERY_INTERVAL: Duration = Duration::from_secs(1);

const DNS_TYPE_A: u16 = 1;
const DNS_TYPE_PTR: u16 = 12;
const DNS_TYPE_TXT: u16 = 16;
const DNS_TYPE_SRV: u16 = 33;
const DNS_CLASS_IN: u16 = 1;
const DNS_CACHE_FLUSH: u16 = 0x8000;
const DNS_QU: u16 = 0x8000;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("erreur réseau : {0}")]
    Io(#[from] std::io::Error),
    #[error("paquet mDNS invalide : {0}")]
    InvalidPacket(String),
    #[error("réponse HTTP invalide : {0}")]
    InvalidHttp(String),
    #[error("JSON invalide : {0}")]
    InvalidJson(#[from] serde_json::Error),
}

fn invalid(message: &str) -> NetError {
    NetError::InvalidPacket(message.to_string())
}

fn lock_unpoison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------
// Codec DNS (format filaire RFC 1035, noms compressés RFC 6762)
// ---------------------------------------------------------------------------

pub fn encode_name(name: &str, out: &mut Vec<u8>) {
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() {
            continue;
        }
        debug_assert!(label.len() <= 63, "étiquette DNS trop longue");
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
}

/// Décode un nom éventuellement compressé. Renvoie le nom (point final inclus)
/// et l'offset du premier octet après le nom dans le paquet d'origine.
fn decode_name(packet: &[u8], mut offset: usize) -> Result<(String, usize), NetError> {
    let mut labels: Vec<String> = Vec::new();
    let mut jumped = false;
    let mut end_offset = offset;
    let mut hops = 0;
    loop {
        if offset >= packet.len() {
            return Err(invalid("nom tronqué"));
        }
        let len = packet[offset] as usize;
        if len & 0xC0 == 0xC0 {
            if offset + 1 >= packet.len() {
                return Err(invalid("pointeur tronqué"));
            }
            let pointer = ((len & 0x3F) << 8) | packet[offset + 1] as usize;
            if !jumped {
                end_offset = offset + 2;
            }
            jumped = true;
            offset = pointer;
            hops += 1;
            if hops > 32 {
                return Err(invalid("pointeur en boucle"));
            }
            continue;
        }
        if len & 0xC0 != 0 {
            return Err(invalid("type d'étiquette inconnu"));
        }
        offset += 1;
        if len == 0 {
            if !jumped {
                end_offset = offset;
            }
            break;
        }
        if offset + len > packet.len() {
            return Err(invalid("étiquette tronquée"));
        }
        labels.push(String::from_utf8_lossy(&packet[offset..offset + len]).into_owned());
        offset += len;
    }
    Ok((labels.join(".") + ".", end_offset))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    A {
        name: String,
        addr: Ipv4Addr,
        ttl: u32,
    },
    Ptr {
        name: String,
        target: String,
        ttl: u32,
    },
    Srv {
        name: String,
        port: u16,
        target: String,
        ttl: u32,
    },
    Txt {
        name: String,
        entries: Vec<String>,
        ttl: u32,
    },
    Other {
        name: String,
        record_type: u16,
        ttl: u32,
    },
}

/// Parse les questions puis les enregistrements (réponses, autorité, additionnels).
pub fn parse_packet(packet: &[u8]) -> Result<Vec<Record>, NetError> {
    if packet.len() < 12 {
        return Err(invalid("en-tête tronqué"));
    }
    let qd = u16::from_be_bytes([packet[4], packet[5]]) as usize;
    let an = u16::from_be_bytes([packet[6], packet[7]]) as usize;
    let ns = u16::from_be_bytes([packet[8], packet[9]]) as usize;
    let ar = u16::from_be_bytes([packet[10], packet[11]]) as usize;
    let mut offset = 12;
    for _ in 0..qd {
        let (_, next) = decode_name(packet, offset)?;
        offset = next + 4; // QTYPE + QCLASS
        if offset > packet.len() {
            return Err(invalid("question tronquée"));
        }
    }
    let mut records = Vec::with_capacity(an + ns + ar);
    for _ in 0..(an + ns + ar) {
        let (name, next) = decode_name(packet, offset)?;
        offset = next;
        if offset + 10 > packet.len() {
            return Err(invalid("enregistrement tronqué"));
        }
        let record_type = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
        let ttl = u32::from_be_bytes([
            packet[offset + 4],
            packet[offset + 5],
            packet[offset + 6],
            packet[offset + 7],
        ]);
        let rdlen = u16::from_be_bytes([packet[offset + 8], packet[offset + 9]]) as usize;
        let rdata_start = offset + 10;
        let rdata_end = rdata_start + rdlen;
        if rdata_end > packet.len() {
            return Err(invalid("rdata tronquée"));
        }
        let rdata = &packet[rdata_start..rdata_end];
        let record = match record_type {
            DNS_TYPE_A if rdlen == 4 => Record::A {
                name,
                addr: Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]),
                ttl,
            },
            DNS_TYPE_PTR => {
                let (target, _) = decode_name(packet, rdata_start)?;
                Record::Ptr { name, target, ttl }
            }
            DNS_TYPE_SRV if rdlen >= 6 => {
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                let (target, _) = decode_name(packet, rdata_start + 6)?;
                Record::Srv {
                    name,
                    port,
                    target,
                    ttl,
                }
            }
            DNS_TYPE_TXT => {
                let mut entries = Vec::new();
                let mut cursor = 0;
                while cursor < rdata.len() {
                    let len = rdata[cursor] as usize;
                    cursor += 1;
                    if cursor + len > rdata.len() {
                        return Err(invalid("TXT tronqué"));
                    }
                    entries
                        .push(String::from_utf8_lossy(&rdata[cursor..cursor + len]).into_owned());
                    cursor += len;
                }
                Record::Txt { name, entries, ttl }
            }
            _ => Record::Other {
                name,
                record_type,
                ttl,
            },
        };
        records.push(record);
        offset = rdata_end;
    }
    Ok(records)
}

// ---------------------------------------------------------------------------
// Annonces DNS-SD : service _iwd-strike._tcp.local.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LocalService {
    pub instance_name: String,
    pub host_name: String,
    pub addr: Ipv4Addr,
    pub port: u16,
    pub instance_id: String,
    pub pseudo: String,
}

fn push_record_header(
    out: &mut Vec<u8>,
    name: &str,
    record_type: u16,
    class: u16,
    ttl: u32,
    rdlen: usize,
) {
    encode_name(name, out);
    out.extend_from_slice(&record_type.to_be_bytes());
    out.extend_from_slice(&class.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&(rdlen as u16).to_be_bytes());
}

/// Construit une annonce (ou un goodbye si ttl = 0) : PTR, SRV, TXT et A.
pub fn build_announcement(service: &LocalService, ttl: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0]); // ID nul en mDNS
    out.extend_from_slice(&0x8400u16.to_be_bytes()); // réponse authoritative
    out.extend_from_slice(&0u16.to_be_bytes()); // QDCOUNT
    out.extend_from_slice(&4u16.to_be_bytes()); // ANCOUNT
    out.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    out.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT

    let mut ptr = Vec::new();
    encode_name(&service.instance_name, &mut ptr);
    push_record_header(
        &mut out,
        SERVICE_TYPE,
        DNS_TYPE_PTR,
        DNS_CLASS_IN,
        ttl,
        ptr.len(),
    );
    out.extend_from_slice(&ptr);

    let mut srv = Vec::new();
    srv.extend_from_slice(&0u16.to_be_bytes()); // priorité
    srv.extend_from_slice(&0u16.to_be_bytes()); // poids
    srv.extend_from_slice(&service.port.to_be_bytes());
    encode_name(&service.host_name, &mut srv);
    push_record_header(
        &mut out,
        &service.instance_name,
        DNS_TYPE_SRV,
        DNS_CLASS_IN | DNS_CACHE_FLUSH,
        ttl,
        srv.len(),
    );
    out.extend_from_slice(&srv);

    let mut txt = Vec::new();
    let entries = [
        format!("v={PROTOCOL_VERSION}"),
        format!("id={}", service.instance_id),
        format!("pseudo={}", service.pseudo),
    ];
    for entry in &entries {
        let bytes = entry.as_bytes();
        let len = bytes.len().min(255);
        txt.push(len as u8);
        txt.extend_from_slice(&bytes[..len]);
    }
    push_record_header(
        &mut out,
        &service.instance_name,
        DNS_TYPE_TXT,
        DNS_CLASS_IN | DNS_CACHE_FLUSH,
        ttl,
        txt.len(),
    );
    out.extend_from_slice(&txt);

    push_record_header(
        &mut out,
        &service.host_name,
        DNS_TYPE_A,
        DNS_CLASS_IN | DNS_CACHE_FLUSH,
        ttl,
        4,
    );
    out.extend_from_slice(&service.addr.octets());

    out
}

/// Requête PTR sur le type de service. En repli sans multicast, le bit QU
/// demande une réponse unicast au port éphémère de l'émetteur.
pub fn build_query(unicast_response: bool) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&0u16.to_be_bytes()); // flags
    out.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    encode_name(SERVICE_TYPE, &mut out);
    out.extend_from_slice(&DNS_TYPE_PTR.to_be_bytes());
    let qclass = if unicast_response {
        DNS_CLASS_IN | DNS_QU
    } else {
        DNS_CLASS_IN
    };
    out.extend_from_slice(&qclass.to_be_bytes());
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryResponse {
    Multicast,
    Unicast,
}

/// Repère une question PTR pour notre service et le mode de réponse demandé.
/// Les réponses (bit QR) et les questions sans rapport sont ignorées.
pub fn service_query_response(packet: &[u8]) -> Result<Option<QueryResponse>, NetError> {
    if packet.len() < 12 {
        return Err(invalid("en-tête tronqué"));
    }
    let flags = u16::from_be_bytes([packet[2], packet[3]]);
    if flags & 0x8000 != 0 {
        return Ok(None);
    }
    let qd = u16::from_be_bytes([packet[4], packet[5]]) as usize;
    let mut offset = 12;
    let mut response = None;
    for _ in 0..qd {
        let (name, next) = decode_name(packet, offset)?;
        offset = next;
        if offset + 4 > packet.len() {
            return Err(invalid("question tronquée"));
        }
        let record_type = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
        let class = u16::from_be_bytes([packet[offset + 2], packet[offset + 3]]);
        offset += 4;
        if name == SERVICE_TYPE && (record_type == DNS_TYPE_PTR || record_type == 255) {
            response = Some(if class & DNS_QU != 0 {
                QueryResponse::Unicast
            } else {
                QueryResponse::Multicast
            });
        }
    }
    Ok(response)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceInfo {
    pub instance_id: String,
    pub pseudo: String,
    pub protocol_version: u16,
    pub instance_name: String,
    pub host_name: String,
    pub addr: Ipv4Addr,
    pub port: u16,
}

#[derive(Debug, Default)]
pub struct DiscoveryUpdate {
    pub discovered: Vec<ServiceInfo>,
    pub removed: Vec<String>, // noms d'instance annoncés en goodbye (TTL=0)
}

/// Agrège les enregistrements d'un paquet en services découvrables.
pub fn aggregate_records(records: &[Record]) -> DiscoveryUpdate {
    let mut update = DiscoveryUpdate::default();
    let mut ptr_instances: Vec<String> = Vec::new();
    let mut srv: HashMap<String, (u16, String, u32)> = HashMap::new();
    let mut txt: HashMap<String, (Vec<String>, u32)> = HashMap::new();
    let mut addrs: HashMap<String, (Ipv4Addr, u32)> = HashMap::new();
    for record in records {
        match record {
            Record::Ptr { name, target, ttl } => {
                if name == SERVICE_TYPE {
                    if *ttl == 0 {
                        update.removed.push(target.clone());
                    } else {
                        ptr_instances.push(target.clone());
                    }
                }
            }
            Record::Srv {
                name,
                port,
                target,
                ttl,
            } => {
                srv.insert(name.clone(), (*port, target.clone(), *ttl));
            }
            Record::Txt { name, entries, ttl } => {
                txt.insert(name.clone(), (entries.clone(), *ttl));
            }
            Record::A { name, addr, ttl } => {
                addrs.insert(name.clone(), (*addr, *ttl));
            }
            Record::Other { .. } => {}
        }
    }
    let mut candidates = ptr_instances;
    for name in srv.keys() {
        if !candidates.contains(name) {
            candidates.push(name.clone());
        }
    }
    for name in candidates {
        if update.removed.contains(&name) {
            continue;
        }
        let Some((port, target, srv_ttl)) = srv.get(&name) else {
            continue;
        };
        if *srv_ttl == 0 {
            update.removed.push(name.clone());
            continue;
        }
        let Some((entries, txt_ttl)) = txt.get(&name) else {
            continue;
        };
        if *txt_ttl == 0 {
            update.removed.push(name.clone());
            continue;
        }
        let Some((addr, addr_ttl)) = addrs.get(target) else {
            continue;
        };
        if *addr_ttl == 0 {
            continue;
        }
        let mut instance_id = None;
        let mut pseudo = None;
        let mut version = None;
        for entry in entries {
            if let Some(value) = entry.strip_prefix("id=") {
                instance_id = Some(value.to_string());
            } else if let Some(value) = entry.strip_prefix("pseudo=") {
                pseudo = Some(value.to_string());
            } else if let Some(value) = entry.strip_prefix("v=") {
                version = value.parse::<u16>().ok();
            }
        }
        let (Some(instance_id), Some(pseudo)) = (instance_id, pseudo) else {
            continue;
        };
        update.discovered.push(ServiceInfo {
            instance_id,
            pseudo,
            protocol_version: version.unwrap_or(0),
            instance_name: name.clone(),
            host_name: target.clone(),
            addr: *addr,
            port: *port,
        });
    }
    update
}

// ---------------------------------------------------------------------------
// Socket de découverte mDNS
// ---------------------------------------------------------------------------

pub struct DiscoverySocket {
    socket: UdpSocket,
    pub multicast: bool,
}

#[derive(Debug)]
pub struct ReceivedPacket {
    pub bytes: Vec<u8>,
    pub source: SocketAddr,
}

impl DiscoverySocket {
    /// Écoute le multicast mDNS sur le port 5353. En cas d'échec (par exemple si
    /// Avahi occupe déjà le port), repli sur un port éphémère : la découverte se
    /// fait par requêtes actives en unicast (bit QU) et les départs sont détectés
    /// par les échecs de polling HTTP.
    pub fn bind() -> std::io::Result<Self> {
        if let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, MDNS_PORT)) {
            if socket
                .join_multicast_v4(&MDNS_GROUP, &Ipv4Addr::UNSPECIFIED)
                .is_ok()
            {
                socket.set_read_timeout(Some(Duration::from_millis(250)))?;
                return Ok(Self {
                    socket,
                    multicast: true,
                });
            }
        }
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_read_timeout(Some(Duration::from_millis(250)))?;
        Ok(Self {
            socket,
            multicast: false,
        })
    }

    pub fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self {
            socket: self.socket.try_clone()?,
            multicast: self.multicast,
        })
    }

    fn send_to(&self, packet: &[u8], target: SocketAddr) -> std::io::Result<()> {
        self.socket.send_to(packet, target)?;
        Ok(())
    }

    pub fn send_to_multicast(&self, packet: &[u8]) -> std::io::Result<()> {
        self.send_to(
            packet,
            SocketAddr::V4(SocketAddrV4::new(MDNS_GROUP, MDNS_PORT)),
        )
    }

    /// Annonce le service. ttl = 0 envoie un goodbye packet (départ propre).
    pub fn announce(&self, service: &LocalService, ttl: u32) -> std::io::Result<()> {
        self.send_to_multicast(&build_announcement(service, ttl))
    }

    /// Répond à une requête QU directement à son émetteur.
    pub fn announce_to(
        &self,
        service: &LocalService,
        ttl: u32,
        target: SocketAddr,
    ) -> std::io::Result<()> {
        self.send_to(&build_announcement(service, ttl), target)
    }

    pub fn query(&self) -> std::io::Result<()> {
        self.send_to_multicast(&build_query(!self.multicast))
    }

    /// Reçoit un paquet brut et son expéditeur. Un timeout donne Ok(None).
    pub fn receive_packet(&self) -> Result<Option<ReceivedPacket>, NetError> {
        let mut buffer = [0u8; 9000];
        match self.socket.recv_from(&mut buffer) {
            Ok((len, source)) => Ok(Some(ReceivedPacket {
                bytes: buffer[..len].to_vec(),
                source,
            })),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                Ok(None)
            }
            Err(error) => Err(NetError::Io(error)),
        }
    }

    /// Reçoit et décode un paquet. Un timeout donne Ok(None).
    pub fn receive(&self) -> Result<Option<Vec<Record>>, NetError> {
        self.receive_packet()?
            .map(|packet| parse_packet(&packet.bytes))
            .transpose()
    }
}

// ---------------------------------------------------------------------------
// État HTTP : chaque instance sert GET /state, les pairs interrogent en unicast
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StateResponse {
    pub instance_id: String,
    pub pseudo: String,
    pub protocol_version: u16,
    pub clicks: u64,
}

#[derive(Debug, Clone)]
pub struct LocalIdentity {
    pub instance_id: String,
    pub pseudo: String,
}

pub struct StateServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl StateServer {
    /// Sert l'état courant sur un port éphémère annoncé dans l'enregistrement SRV.
    pub fn spawn(
        shared: Arc<Mutex<SharedState>>,
        identity: Arc<Mutex<LocalIdentity>>,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&shutdown);
        let handle = thread::spawn(move || loop {
            if flag.load(Ordering::Relaxed) {
                break;
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
                    let mut buffer = [0u8; 2048];
                    let Ok(len) = stream.read(&mut buffer) else {
                        continue;
                    };
                    let request = String::from_utf8_lossy(&buffer[..len]);
                    if request.starts_with("GET /state") {
                        let (clicks, id) = {
                            let state = shared.lock().unwrap_or_else(|p| p.into_inner());
                            let id = identity.lock().unwrap_or_else(|p| p.into_inner());
                            (state.counter.total(), id.clone())
                        };
                        let body = serde_json::to_string(&StateResponse {
                            instance_id: id.instance_id,
                            pseudo: id.pseudo,
                            protocol_version: PROTOCOL_VERSION,
                            clicks,
                        })
                        .unwrap_or_else(|_| "{}".to_string());
                        let response = format!(
                            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(response.as_bytes());
                    } else {
                        let _ = stream
                            .write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        });
        Ok(Self {
            port,
            shutdown,
            handle: Some(handle),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for StateServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Interroge le endpoint /state d'un pair en unicast.
pub fn fetch_state(
    addr: Ipv4Addr,
    port: u16,
    timeout: Duration,
) -> Result<StateResponse, NetError> {
    let address = SocketAddr::V4(SocketAddrV4::new(addr, port));
    let mut stream = TcpStream::connect_timeout(&address, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    stream.write_all(b"GET /state HTTP/1.0\r\nHost: iwd-strike\r\n\r\n")?;
    let mut raw = Vec::new();
    stream.take(64 * 1024).read_to_end(&mut raw)?;
    let text = String::from_utf8_lossy(&raw);
    let body = text
        .split("\r\n\r\n")
        .nth(1)
        .ok_or_else(|| NetError::InvalidHttp("corps absent".to_string()))?;
    Ok(serde_json::from_str(body.trim())?)
}

// ---------------------------------------------------------------------------
// Registre des pairs : présence et classement
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Peer {
    pub info: ServiceInfo,
    pub clicks: u64,
    pub missed_polls: u32,
}

#[derive(Debug, Default)]
pub struct PeerRegistry {
    peers: HashMap<String, Peer>, // clé : instance_id
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedPeer {
    pub instance_id: String,
    pub pseudo: String,
    pub clicks: u64,
    pub rank: usize,
    pub is_self: bool,
}

impl PeerRegistry {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Intègre une découverte mDNS. Le goodbye retire le pair immédiatement ;
    /// les versions de protocole différentes sont ignorées.
    pub fn apply_discovery(&mut self, update: DiscoveryUpdate, self_id: &str) {
        for info in update.discovered {
            if info.instance_id == self_id || info.protocol_version != PROTOCOL_VERSION {
                continue;
            }
            self.peers
                .entry(info.instance_id.clone())
                .and_modify(|peer| {
                    peer.info = info.clone();
                    peer.missed_polls = 0;
                })
                .or_insert(Peer {
                    info,
                    clicks: 0,
                    missed_polls: 0,
                });
        }
        for instance_name in update.removed {
            self.peers
                .retain(|_, peer| peer.info.instance_name != instance_name);
        }
    }

    /// Photographie les cibles sans garder le verrou pendant les entrées/sorties réseau.
    pub fn polling_targets(&self) -> Vec<(String, Ipv4Addr, u16)> {
        self.peers
            .values()
            .map(|peer| {
                (peer.info.instance_id.clone(), peer.info.addr, peer.info.port)
            })
            .collect()
    }

    /// Un poll réussi met à jour les clics et le pseudo ; un échec ou une identité
    /// incohérente compte pour la détection de crash (voir evict_unreachable).
    pub fn record_poll(&mut self, instance_id: &str, result: Result<StateResponse, NetError>) {
        match result {
            Ok(state)
                if state.instance_id == instance_id
                    && state.protocol_version == PROTOCOL_VERSION =>
            {
                if let Some(peer) = self.peers.get_mut(instance_id) {
                    peer.clicks = state.clicks;
                    peer.info.pseudo = state.pseudo;
                    peer.missed_polls = 0;
                }
            }
            Ok(_) | Err(_) => {
                if let Some(peer) = self.peers.get_mut(instance_id) {
                    peer.missed_polls += 1;
                }
            }
        }
    }

    /// Retire les pairs injoignables après MAX_MISSED_POLLS échecs (crash ou
    /// arrêt forcé, sans goodbye packet).
    pub fn evict_unreachable(&mut self) {
        self.peers
            .retain(|_, peer| peer.missed_polls < MAX_MISSED_POLLS);
    }

    pub fn len(&self) -> usize {
        self.peers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }

    /// Classement décroissant par clics, départage stable par instance_id pour
    /// éviter toute oscillation à clics égaux. Inclut le joueur local.
    pub fn ranking(&self, self_id: &str, self_pseudo: &str, self_clicks: u64) -> Vec<RankedPeer> {
        let mut rows: Vec<(String, String, u64, bool)> = self
            .peers
            .values()
            .map(|peer| {
                (
                    peer.info.instance_id.clone(),
                    peer.info.pseudo.clone(),
                    peer.clicks,
                    false,
                )
            })
            .collect();
        rows.push((
            self_id.to_string(),
            self_pseudo.to_string(),
            self_clicks,
            true,
        ));
        rows.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        rows.into_iter()
            .enumerate()
            .map(
                |(index, (instance_id, pseudo, clicks, is_self))| RankedPeer {
                    instance_id,
                    pseudo,
                    clicks,
                    rank: index + 1,
                    is_self,
                },
            )
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Identité locale : pseudonymes et configuration persistée
// ---------------------------------------------------------------------------

pub const PSEUDO_POOL: [&str; 20] = [
    "ClutchKing",
    "NoScopeNico",
    "FragMachine",
    "PixelPapou",
    "LagSwitch",
    "CampCraft",
    "HeadshotHugo",
    "NoobMaster",
    "RageQuit",
    "GGWP",
    "SpawnCamper",
    "DeagleDan",
    "TurboTac",
    "SnipeSainte",
    "ClickClac",
    "DoubleTap",
    "WomboCombo",
    "AFKAlex",
    "BeretPower",
    "StubbaFan",
];

/// Premier lancement : tire un pseudo dans le pool en excluant ceux déjà présents
/// sur le réseau. Si le pool est épuisé, ajoute un suffixe numérique.
pub fn pick_first_launch_pseudo(taken: &HashSet<String>, rng: &mut impl Rng) -> String {
    let available: Vec<&str> = PSEUDO_POOL
        .iter()
        .copied()
        .filter(|pseudo| !taken.contains(*pseudo))
        .collect();
    if !available.is_empty() {
        return available[rng.gen_range(0..available.len())].to_string();
    }
    let base = PSEUDO_POOL[rng.gen_range(0..PSEUDO_POOL.len())];
    format!("{base}-{}", rng.gen_range(10..100))
}

/// UUID v4 généré sans dépendance supplémentaire.
pub fn generate_instance_id(rng: &mut impl Rng) -> String {
    let mut bytes = [0u8; 16];
    rng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0F) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3F) | 0x80; // variante RFC 4122
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LocalConfig {
    pub instance_id: String,
    pub pseudo: String,
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE_NAME)
}

pub fn load_config(data_dir: &Path) -> Result<Option<LocalConfig>, NetError> {
    let path = config_path(data_dir);
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    Ok(Some(serde_json::from_str(&raw)?))
}

/// Écriture atomique : fichier temporaire puis renommage, comme les sauvegardes V1.
pub fn save_config(data_dir: &Path, config: &LocalConfig) -> Result<(), NetError> {
    std::fs::create_dir_all(data_dir)?;
    let raw = serde_json::to_string_pretty(config)?;
    let temporary = config_path(data_dir).with_extension("json.tmp");
    std::fs::write(&temporary, raw)?;
    std::fs::rename(temporary, config_path(data_dir))?;
    Ok(())
}

/// Recharge la configuration existante, ou crée et persiste immédiatement une
/// identité neuve (UUID + pseudo aléatoire évitant ceux du réseau).
pub fn load_or_create_config(
    data_dir: &Path,
    taken: &HashSet<String>,
    rng: &mut impl Rng,
) -> Result<LocalConfig, NetError> {
    if let Some(config) = load_config(data_dir)? {
        return Ok(config);
    }
    let config = LocalConfig {
        instance_id: generate_instance_id(rng),
        pseudo: pick_first_launch_pseudo(taken, rng),
    };
    save_config(data_dir, &config)?;
    Ok(config)
}

// ---------------------------------------------------------------------------
// Runtime réseau : cycle de vie, découverte et polling
// ---------------------------------------------------------------------------

/// Choisit l'interface IPv4 qui atteint le groupe multicast. La connexion UDP
/// n'envoie aucun paquet ; loopback reste un repli de diagnostic hors LAN.
fn local_ipv4() -> Ipv4Addr {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect(SocketAddr::V4(SocketAddrV4::new(MDNS_GROUP, MDNS_PORT)))?;
            socket.local_addr()
        })
        .ok()
        .and_then(|address| match address {
            SocketAddr::V4(address) => Some(*address.ip()),
            SocketAddr::V6(_) => None,
        })
        .filter(|address| !address.is_unspecified())
        .unwrap_or(Ipv4Addr::LOCALHOST)
}

fn local_service(config: &LocalConfig, addr: Ipv4Addr, port: u16) -> LocalService {
    LocalService {
        instance_name: format!("{}.{}", config.instance_id, SERVICE_TYPE),
        host_name: format!("iwd-{}.local.", config.instance_id),
        addr,
        port,
        instance_id: config.instance_id.clone(),
        pseudo: config.pseudo.clone(),
    }
}

/// Écoute les annonces pendant le premier lancement pour éviter les pseudos déjà pris.
fn listen_for_pseudos(
    socket: &DiscoverySocket,
    duration: Duration,
) -> Result<HashSet<String>, NetError> {
    socket.query()?;
    let started = Instant::now();
    let mut taken = HashSet::new();
    while started.elapsed() < duration {
        match socket.receive() {
            Ok(Some(records)) => {
                for info in aggregate_records(&records).discovered {
                    taken.insert(info.pseudo);
                }
            }
            Ok(None) => {}
            Err(NetError::InvalidPacket(_)) => {
                // Un paquet malformé d'un autre périphérique ne bloque pas le lancement.
            }
            Err(error) => return Err(error),
        }
    }
    Ok(taken)
}

const fn poll_interval(panel_open: bool) -> Duration {
    if panel_open {
        POLL_INTERVAL_PANEL_OPEN
    } else {
        POLL_INTERVAL_PANEL_CLOSED
    }
}

/// Possède les threads et les sockets. Sa fermeture envoie le goodbye mDNS puis
/// arrête le serveur HTTP ; le `Drop` garantit ce nettoyage à la sortie d'eframe.
pub struct NetworkHandle {
    shutdown: Arc<AtomicBool>,
    panel_open: Arc<AtomicBool>,
    discovery: Option<JoinHandle<()>>,
    polling: Option<JoinHandle<()>>,
    socket: Option<DiscoverySocket>,
    service: LocalService,
    server: Option<StateServer>,
    registry: Arc<Mutex<PeerRegistry>>,
    identity: Arc<Mutex<LocalIdentity>>,
    shared: Arc<Mutex<SharedState>>,
}

impl NetworkHandle {
    pub fn spawn(data_dir: &Path, shared: Arc<Mutex<SharedState>>) -> Result<Self, NetError> {
        let socket = DiscoverySocket::bind()?;
        let config = match load_config(data_dir)? {
            Some(config) => config,
            None => {
                let taken = match listen_for_pseudos(&socket, FIRST_LAUNCH_LISTEN) {
                    Ok(taken) => taken,
                    Err(error) => {
                        eprintln!(
                            "iWD Strike Counter : écoute initiale mDNS impossible : {error}"
                        );
                        HashSet::new()
                    }
                };
                let mut rng = rand::thread_rng();
                load_or_create_config(data_dir, &taken, &mut rng)?
            }
        };

        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: config.instance_id.clone(),
            pseudo: config.pseudo.clone(),
        }));
        let server = StateServer::spawn(Arc::clone(&shared), Arc::clone(&identity))?;
        let service = local_service(&config, local_ipv4(), server.port());
        let registry = Arc::new(Mutex::new(PeerRegistry::new()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let panel_open = Arc::new(AtomicBool::new(false));

        let discovery = spawn_discovery(
            socket.try_clone()?,
            service.clone(),
            config.instance_id.clone(),
            Arc::clone(&registry),
            Arc::clone(&shutdown),
        )?;
        let polling = match spawn_polling(
            Arc::clone(&registry),
            Arc::clone(&shutdown),
            Arc::clone(&panel_open),
        ) {
            Ok(handle) => handle,
            Err(error) => {
                shutdown.store(true, Ordering::Release);
                let _ = discovery.join();
                let _ = socket.announce(&service, 0);
                return Err(NetError::Io(error));
            }
        };

        Ok(Self {
            shutdown,
            panel_open,
            discovery: Some(discovery),
            polling: Some(polling),
            socket: Some(socket),
            service,
            server: Some(server),
            registry,
            identity,
            shared,
        })
    }

    /// Instantané prêt pour la future IHM, joueur local inclus.
    pub fn ranking(&self) -> Vec<RankedPeer> {
        let self_clicks = lock_unpoison(&self.shared).counter.total();
        let identity = lock_unpoison(&self.identity).clone();
        let registry = lock_unpoison(&self.registry);
        registry.ranking(&identity.instance_id, &identity.pseudo, self_clicks)
    }

    pub fn identity(&self) -> LocalIdentity {
        lock_unpoison(&self.identity).clone()
    }

    /// À appeler par la future IHM lorsque le panneau Classement change de visibilité.
    pub fn set_panel_open(&self, open: bool) {
        self.panel_open.store(open, Ordering::Release);
        if let Some(handle) = self.polling.as_ref() {
            handle.thread().unpark();
        }
    }

    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.polling.as_ref() {
            handle.thread().unpark();
        }
        if let Some(handle) = self.discovery.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.polling.take() {
            let _ = handle.join();
        }
        if let Some(socket) = self.socket.take() {
            if let Err(error) = socket.announce(&self.service, 0) {
                eprintln!("iWD Strike Counter : goodbye mDNS impossible : {error}");
            }
        }
        drop(self.server.take());
    }
}

impl Drop for NetworkHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn spawn_discovery(
    socket: DiscoverySocket,
    service: LocalService,
    self_id: String,
    registry: Arc<Mutex<PeerRegistry>>,
    shutdown: Arc<AtomicBool>,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("iwd-mdns".into())
        .spawn(move || {
            if let Err(error) = socket.announce(&service, ANNOUNCE_TTL) {
                eprintln!("iWD Strike Counter : annonce mDNS impossible : {error}");
            }
            if let Err(error) = socket.query() {
                eprintln!("iWD Strike Counter : requête mDNS impossible : {error}");
            }
            let mut last_announce = Instant::now();
            let mut last_query = last_announce;
            let query_interval = if socket.multicast {
                MULTICAST_QUERY_INTERVAL
            } else {
                FALLBACK_QUERY_INTERVAL
            };

            while !shutdown.load(Ordering::Acquire) {
                let now = Instant::now();
                if now.duration_since(last_announce) >= ANNOUNCE_INTERVAL {
                    if let Err(error) = socket.announce(&service, ANNOUNCE_TTL) {
                        eprintln!("iWD Strike Counter : annonce mDNS impossible : {error}");
                    }
                    last_announce = now;
                }
                if now.duration_since(last_query) >= query_interval {
                    if let Err(error) = socket.query() {
                        eprintln!("iWD Strike Counter : requête mDNS impossible : {error}");
                    }
                    last_query = now;
                }

                match socket.receive_packet() {
                    Ok(Some(packet)) => {
                        if let Ok(Some(response)) = service_query_response(&packet.bytes) {
                            let unicast = response == QueryResponse::Unicast
                                || packet.source.port() != MDNS_PORT;
                            let result = if unicast {
                                socket.announce_to(&service, ANNOUNCE_TTL, packet.source)
                            } else {
                                socket.announce(&service, ANNOUNCE_TTL)
                            };
                            if let Err(error) = result {
                                eprintln!(
                                    "iWD Strike Counter : réponse mDNS impossible : {error}"
                                );
                            }
                        }
                        if let Ok(records) = parse_packet(&packet.bytes) {
                            lock_unpoison(&registry)
                                .apply_discovery(aggregate_records(&records), &self_id);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("iWD Strike Counter : réception mDNS impossible : {error}");
                        thread::sleep(Duration::from_millis(250));
                    }
                }
            }
        })
}

fn spawn_polling(
    registry: Arc<Mutex<PeerRegistry>>,
    shutdown: Arc<AtomicBool>,
    panel_open: Arc<AtomicBool>,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("iwd-polling".into())
        .spawn(move || {
            while !shutdown.load(Ordering::Acquire) {
                let targets = lock_unpoison(&registry).polling_targets();
                for (instance_id, addr, port) in targets {
                    if shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    let result = fetch_state(addr, port, HTTP_TIMEOUT);
                    lock_unpoison(&registry).record_poll(&instance_id, result);
                }
                lock_unpoison(&registry).evict_unreachable();
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                thread::park_timeout(poll_interval(panel_open.load(Ordering::Acquire)));
            }
        })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Snapshot;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn fake_service(instance_id: &str, pseudo: &str, port: u16) -> LocalService {
        LocalService {
            instance_name: format!("{instance_id}.{SERVICE_TYPE}"),
            host_name: format!("iwd-{instance_id}.local."),
            addr: Ipv4Addr::new(192, 168, 1, 42),
            port,
            instance_id: instance_id.to_string(),
            pseudo: pseudo.to_string(),
        }
    }

    fn state(instance_id: &str, pseudo: &str, clicks: u64) -> StateResponse {
        StateResponse {
            instance_id: instance_id.to_string(),
            pseudo: pseudo.to_string(),
            protocol_version: PROTOCOL_VERSION,
            clicks,
        }
    }

    fn discover(registry: &mut PeerRegistry, service: &LocalService) {
        let packet = build_announcement(service, ANNOUNCE_TTL);
        let records = parse_packet(&packet).unwrap();
        registry.apply_discovery(aggregate_records(&records), "self");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("iwd-net-test-{tag}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn dns_names_roundtrip_with_compression() {
        let mut packet = vec![0u8; 12];
        encode_name("iwd-abcd.local.", &mut packet);
        let (name, end) = decode_name(&packet, 12).unwrap();
        assert_eq!(name, "iwd-abcd.local.");
        assert_eq!(end, packet.len());
        let pointer_offset = packet.len();
        packet.extend_from_slice(&[0xC0, 0x0C]);
        let (name, end) = decode_name(&packet, pointer_offset).unwrap();
        assert_eq!(name, "iwd-abcd.local.");
        assert_eq!(end, pointer_offset + 2);
    }

    #[test]
    fn truncated_packets_are_rejected() {
        assert!(parse_packet(&[0u8; 5]).is_err());
        assert!(decode_name(&[0x05, b'a'], 0).is_err());
    }

    #[test]
    fn query_packets_parse_without_records() {
        assert!(parse_packet(&build_query(false)).unwrap().is_empty());
        assert!(parse_packet(&build_query(true)).unwrap().is_empty());
    }

    #[test]
    fn queries_select_multicast_or_unicast_responses() {
        assert_eq!(
            service_query_response(&build_query(false)).unwrap(),
            Some(QueryResponse::Multicast)
        );
        assert_eq!(
            service_query_response(&build_query(true)).unwrap(),
            Some(QueryResponse::Unicast)
        );
        let service = fake_service("peer-1", "Alice", 4001);
        assert_eq!(
            service_query_response(&build_announcement(&service, ANNOUNCE_TTL)).unwrap(),
            None
        );
    }

    #[test]
    fn announcement_is_parsed_back_into_a_service() {
        let service = fake_service("peer-1", "ClutchKönig", 47833);
        let packet = build_announcement(&service, ANNOUNCE_TTL);
        let records = parse_packet(&packet).unwrap();
        let update = aggregate_records(&records);
        assert!(update.removed.is_empty());
        assert_eq!(update.discovered.len(), 1);
        let found = &update.discovered[0];
        assert_eq!(found.instance_id, "peer-1");
        assert_eq!(found.pseudo, "ClutchKönig");
        assert_eq!(found.port, 47833);
        assert_eq!(found.addr, Ipv4Addr::new(192, 168, 1, 42));
        assert_eq!(found.protocol_version, PROTOCOL_VERSION);
    }

    #[test]
    fn runtime_service_name_roundtrips_with_a_uuid() {
        let rng = &mut StdRng::seed_from_u64(11);
        let config = LocalConfig {
            instance_id: generate_instance_id(rng),
            pseudo: "ClutchKing".to_string(),
        };
        let service = local_service(&config, Ipv4Addr::new(192, 168, 1, 42), 4001);
        let packet = build_announcement(&service, ANNOUNCE_TTL);
        let records = parse_packet(&packet).unwrap();
        let update = aggregate_records(&records);
        assert_eq!(update.discovered.len(), 1);
        assert_eq!(update.discovered[0].instance_id, config.instance_id);
        assert_eq!(update.discovered[0].pseudo, config.pseudo);
        assert_eq!(update.discovered[0].port, 4001);
    }

    #[test]
    fn goodbye_packet_removes_the_peer() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        discover(&mut registry, &service);
        assert_eq!(registry.len(), 1);
        let packet = build_announcement(&service, 0);
        let records = parse_packet(&packet).unwrap();
        registry.apply_discovery(aggregate_records(&records), "self");
        assert!(registry.is_empty());
    }

    #[test]
    fn peer_is_evicted_after_three_missed_polls_and_comes_back() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        discover(&mut registry, &service);
        for _ in 0..MAX_MISSED_POLLS {
            registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
            registry.evict_unreachable();
        }
        assert!(registry.is_empty());
        // Une nouvelle annonce (relance) ramène le pair.
        discover(&mut registry, &service);
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn successful_poll_resets_the_missed_counter() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        registry.record_poll("peer-1", Ok(state("peer-1", "Alice", 12)));
        registry.evict_unreachable();
        assert_eq!(registry.len(), 1);
        let rows = registry.ranking("self", "Moi", 0);
        assert_eq!(rows[0].clicks, 12);
        assert_eq!(rows[0].pseudo, "Alice");
    }

    #[test]
    fn polling_rejects_a_mismatched_identity() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        let targets = registry.polling_targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].0, "peer-1");
        assert_eq!(targets[0].2, 4001);

        for _ in 0..MAX_MISSED_POLLS {
            registry.record_poll("peer-1", Ok(state("peer-2", "Alice", 99)));
            registry.evict_unreachable();
        }
        assert!(registry.is_empty());
    }

    #[test]
    fn polling_frequency_follows_panel_visibility() {
        assert_eq!(poll_interval(false), POLL_INTERVAL_PANEL_CLOSED);
        assert_eq!(poll_interval(true), POLL_INTERVAL_PANEL_OPEN);
    }

    #[test]
    fn ranking_orders_by_clicks_then_stable_id() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-b", "Bob", 4001));
        discover(&mut registry, &fake_service("peer-a", "Alice", 4002));
        registry.record_poll("peer-b", Ok(state("peer-b", "Bob", 500)));
        registry.record_poll("peer-a", Ok(state("peer-a", "Alice", 500)));
        let rows = registry.ranking("self", "Moi", 500);
        let ids: Vec<&str> = rows.iter().map(|row| row.instance_id.as_str()).collect();
        // Trois joueurs à 500 clics : départage par instance_id croissant.
        assert_eq!(ids, vec!["peer-a", "peer-b", "self"]);
        assert_eq!(rows[0].rank, 1);
        assert_eq!(rows[2].rank, 3);
        assert!(rows[2].is_self);
        let rows = registry.ranking("self", "Moi", 900);
        assert_eq!(rows[0].instance_id, "self");
        assert!(rows[0].is_self);
    }

    #[test]
    fn first_launch_pseudo_avoids_taken_names() {
        let rng = &mut StdRng::seed_from_u64(3);
        let taken: HashSet<String> = PSEUDO_POOL
            .iter()
            .filter(|pseudo| **pseudo != "GGWP")
            .map(|pseudo| pseudo.to_string())
            .collect();
        assert_eq!(pick_first_launch_pseudo(&taken, rng), "GGWP");
    }

    #[test]
    fn first_launch_pseudo_adds_a_suffix_when_the_pool_is_exhausted() {
        let rng = &mut StdRng::seed_from_u64(4);
        let taken: HashSet<String> = PSEUDO_POOL
            .iter()
            .map(|pseudo| pseudo.to_string())
            .collect();
        let pseudo = pick_first_launch_pseudo(&taken, rng);
        assert!(pseudo.contains('-'));
        assert!(!taken.contains(&pseudo));
    }

    #[test]
    fn instance_id_looks_like_a_uuid_v4() {
        let rng = &mut StdRng::seed_from_u64(5);
        let id = generate_instance_id(rng);
        assert_eq!(id.len(), 36);
        for (index, ch) in id.chars().enumerate() {
            if [8, 13, 18, 23].contains(&index) {
                assert_eq!(ch, '-');
            } else {
                assert!(ch.is_ascii_hexdigit());
            }
        }
        assert_eq!(id.chars().nth(14), Some('4'));
        assert!(matches!(id.chars().nth(19), Some('8' | '9' | 'a' | 'b')));
    }

    #[test]
    fn config_is_persisted_and_reused() {
        let dir = temp_dir("config");
        let rng = &mut StdRng::seed_from_u64(7);
        let taken = HashSet::new();
        let first = load_or_create_config(&dir, &taken, rng).unwrap();
        assert!(config_path(&dir).exists());
        let second = load_or_create_config(&dir, &taken, rng).unwrap();
        assert_eq!(first, second);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn http_state_server_answers_the_polling_client() {
        let shared = Arc::new(Mutex::new(SharedState::new(Snapshot {
            epoch: 1,
            sequence: 0,
            total: 42,
        })));
        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: "self".to_string(),
            pseudo: "Moi".to_string(),
        }));
        let server = StateServer::spawn(Arc::clone(&shared), Arc::clone(&identity)).unwrap();
        let response =
            fetch_state(Ipv4Addr::LOCALHOST, server.port(), Duration::from_secs(2)).unwrap();
        assert_eq!(response.clicks, 42);
        assert_eq!(response.pseudo, "Moi");
        assert_eq!(response.instance_id, "self");
        assert_eq!(response.protocol_version, PROTOCOL_VERSION);
    }
}

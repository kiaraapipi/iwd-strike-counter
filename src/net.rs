//! Mise en réseau local (V2) : découverte mDNS/DNS-SD, état HTTP, présence et classement.
//!
//! Lot 5 : le runtime V2 est alimenté par le domaine partagé et annoncé seulement
//! après l'initialisation OpenGL. L'ancien runtime de protocole 1 n'est pas déclaré
//! dans `main.rs` : aucun faux champ V2 n'est construit depuis le compteur V1.
//! Ce module conserve sa pile std, serde, serde_json et rand. La dépendance Linux
//! `nix`, ajoutée pour l'arrêt non bloquant de la capture evdev, est documentée
//! séparément dans `tests/LOT5-INTEGRATION.md`.

#[cfg(target_os = "linux")]
mod linux_socket;

mod interfaces;

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::core::v2::DomainState;

pub const SERVICE_TYPE: &str = "_iwd-strike._tcp.local.";
pub const PROTOCOL_VERSION: u16 = 2;
pub const MDNS_PORT: u16 = 5353;
pub const MDNS_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
pub const POLL_INTERVAL_PANEL_CLOSED: Duration = Duration::from_secs(5);
pub const POLL_INTERVAL_PANEL_OPEN: Duration = Duration::from_secs(1);
pub const MAX_MISSED_POLLS: u32 = 3;
pub const HTTP_TIMEOUT: Duration = Duration::from_millis(800);
pub const CONFIG_FILE_NAME: &str = "network.json";
pub const ANNOUNCE_TTL: u32 = 120;
pub const FIRST_LAUNCH_LISTEN: Duration = Duration::from_secs(2);
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(30);
const MULTICAST_QUERY_INTERVAL: Duration = Duration::from_secs(5);
const FALLBACK_QUERY_INTERVAL: Duration = Duration::from_secs(1);
const MAX_DISCOVERY_RECORDS: usize = 256;
const MAX_CONCURRENT_POLLS: usize = 8;
const MAX_HTTP_REQUEST_BYTES: usize = 2_048;
const MAX_HTTP_RESPONSE_BYTES: usize = 64 * 1_024;
const MAX_STATE_BODY_BYTES: usize = 4_096;
const MAX_CONFIG_BYTES: u64 = 4_096;
// `instance_id` et `iwd-{instance_id}` doivent tenir dans des labels DNS de 63 octets.
const MAX_INSTANCE_ID_BYTES: usize = 59;
const MAX_PSEUDO_BYTES: usize = 64;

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
    #[error("configuration réseau invalide : {0}")]
    InvalidConfig(String),
    #[error("pair manuel refusé : {0}")]
    ManualPeer(String),
}

fn invalid(message: &str) -> NetError {
    NetError::InvalidPacket(message.to_string())
}

fn lock_unpoison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn identity_problem(instance_id: &str, pseudo: &str) -> Option<String> {
    if instance_id.is_empty() || instance_id.len() > MAX_INSTANCE_ID_BYTES {
        return Some("instance_id vide ou trop long".to_string());
    }
    if !instance_id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Some("instance_id contient des caractères interdits".to_string());
    }
    if pseudo.is_empty() || pseudo.len() > MAX_PSEUDO_BYTES {
        return Some("pseudo vide ou trop long".to_string());
    }
    if pseudo.trim() != pseudo || pseudo.chars().any(|character| character.is_control()) {
        return Some("pseudo invalide".to_string());
    }
    None
}

fn validate_local_identity(instance_id: &str, pseudo: &str) -> Result<(), NetError> {
    match identity_problem(instance_id, pseudo) {
        Some(problem) => Err(NetError::InvalidConfig(problem)),
        None => Ok(()),
    }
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
    #[allow(dead_code)] // Nom DNS conservé pour le diagnostic des recettes LAN.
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
        if identity_problem(&instance_id, &pseudo).is_some() {
            continue;
        }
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
// Cache de découverte : les enregistrements DNS-SD peuvent arriver dans des
// paquets différents. Un PTR actif est obligatoire ; tout goodbye purge le
// service concerné. Le cache est borné et les TTL sont appliqués même sans
// nouveau paquet.
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct CachedRecord {
    record: Record,
    expires_at: Instant,
}

#[derive(Debug, Default)]
struct DiscoveryCache {
    records: Vec<CachedRecord>,
}

fn record_ttl(record: &Record) -> u32 {
    match record {
        Record::A { ttl, .. }
        | Record::Ptr { ttl, .. }
        | Record::Srv { ttl, .. }
        | Record::Txt { ttl, .. }
        | Record::Other { ttl, .. } => *ttl,
    }
}

fn record_key(record: &Record) -> String {
    match record {
        Record::A { name, .. } => format!("A\0{name}"),
        Record::Ptr { name, target, .. } => format!("PTR\0{name}\0{target}"),
        Record::Srv { name, .. } => format!("SRV\0{name}"),
        Record::Txt { name, .. } => format!("TXT\0{name}"),
        Record::Other {
            name, record_type, ..
        } => format!("OTHER\0{name}\0{record_type}"),
    }
}

impl DiscoveryCache {
    fn records(&self) -> Vec<Record> {
        self.records
            .iter()
            .map(|cached| cached.record.clone())
            .collect()
    }

    fn services(&self) -> Vec<ServiceInfo> {
        let records = self.records();
        let ptr_instances: HashSet<String> = records
            .iter()
            .filter_map(|record| match record {
                Record::Ptr { name, target, .. } if name == SERVICE_TYPE => Some(target.clone()),
                _ => None,
            })
            .collect();
        aggregate_records(&records)
            .discovered
            .into_iter()
            .filter(|service| ptr_instances.contains(&service.instance_name))
            .collect()
    }

    fn service_names(&self) -> HashSet<String> {
        self.services()
            .into_iter()
            .map(|service| service.instance_name)
            .collect()
    }

    fn purge_instance(&mut self, instance_name: &str) {
        let hosts: HashSet<String> = self
            .records
            .iter()
            .filter_map(|cached| match &cached.record {
                Record::Srv { name, target, .. } if name == instance_name => Some(target.clone()),
                _ => None,
            })
            .collect();
        self.records.retain(|cached| match &cached.record {
            Record::Ptr { name, target, .. } => name != SERVICE_TYPE || target != instance_name,
            Record::Srv { name, .. } | Record::Txt { name, .. } => name != instance_name,
            Record::Other { name, .. } => name != instance_name,
            Record::A { .. } => true,
        });
        let remaining_hosts: HashSet<String> = self
            .records
            .iter()
            .filter_map(|cached| match &cached.record {
                Record::Srv { target, .. } => Some(target.clone()),
                _ => None,
            })
            .collect();
        self.records.retain(|cached| match &cached.record {
            Record::A { name, .. } => !hosts.contains(name) || remaining_hosts.contains(name),
            _ => true,
        });
    }

    fn purge_record(&mut self, record: &Record) -> Vec<String> {
        match record {
            Record::Ptr { name, target, .. } if name == SERVICE_TYPE => {
                self.purge_instance(target);
                vec![target.clone()]
            }
            Record::Srv { name, .. } | Record::Txt { name, .. } => {
                self.purge_instance(name);
                vec![name.clone()]
            }
            Record::A { name, .. } => {
                let instances: Vec<String> = self
                    .records
                    .iter()
                    .filter_map(|cached| match &cached.record {
                        Record::Srv {
                            name: instance,
                            target,
                            ..
                        } if target == name => Some(instance.clone()),
                        _ => None,
                    })
                    .collect();
                for instance in &instances {
                    self.purge_instance(instance);
                }
                self.records.retain(|cached| match &cached.record {
                    Record::A {
                        name: cached_name, ..
                    } => cached_name != name,
                    _ => true,
                });
                instances
            }
            Record::Other { .. } | Record::Ptr { .. } => Vec::new(),
        }
    }

    fn apply_records(&mut self, records: &[Record], now: Instant) -> DiscoveryUpdate {
        // Les enregistrements expirés restent visibles pour `before`, afin de
        // signaler leur disparition dans cette mise à jour.
        let before = self.service_names();
        let mut removed = Vec::new();

        for record in records {
            let key = record_key(record);
            self.records
                .retain(|cached| record_key(&cached.record) != key);
            if record_ttl(record) == 0 {
                removed.extend(self.purge_record(record));
                continue;
            }
            let Some(expires_at) =
                now.checked_add(Duration::from_secs(u64::from(record_ttl(record))))
            else {
                continue;
            };
            self.records.push(CachedRecord {
                record: record.clone(),
                expires_at,
            });
        }

        self.records.retain(|cached| cached.expires_at > now);
        if self.records.len() > MAX_DISCOVERY_RECORDS {
            self.records.sort_by_key(|cached| cached.expires_at);
            let excess = self.records.len() - MAX_DISCOVERY_RECORDS;
            drop(self.records.drain(0..excess));
        }

        let mut update = DiscoveryUpdate {
            discovered: self.services(),
            removed,
        };
        let after: HashSet<String> = update
            .discovered
            .iter()
            .map(|service| service.instance_name.clone())
            .collect();
        update.removed.extend(before.difference(&after).cloned());
        // Un PTR neuf dans le même paquet réactive le service.
        update.removed.retain(|name| !after.contains(name));
        update.removed.sort();
        update.removed.dedup();
        update
            .discovered
            .sort_by(|left, right| left.instance_name.cmp(&right.instance_name));
        update
    }
}

// ---------------------------------------------------------------------------
// Socket de découverte mDNS
// ---------------------------------------------------------------------------

pub struct DiscoverySocket {
    socket: UdpSocket,
    pub multicast: bool,
    pub local_addr: SocketAddr,
    pub fallback_reason: Option<String>,
}

#[derive(Debug)]
pub struct ReceivedPacket {
    pub bytes: Vec<u8>,
    pub source: SocketAddr,
}

impl DiscoverySocket {
    /// Écoute le multicast mDNS sur le port 5353 avec réutilisation du socket.
    /// Si le système refuse ce mode, un port éphémère conserve les requêtes QU ;
    /// le Pair manuel reste alors disponible dans Paramètres > Diagnostic.
    pub fn bind(interface: Ipv4Addr) -> std::io::Result<Self> {
        #[cfg(target_os = "linux")]
        let primary = linux_socket::bind_mdns_socket(interface, MDNS_GROUP, MDNS_PORT);
        #[cfg(not(target_os = "linux"))]
        let primary = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, MDNS_PORT)).and_then(|socket| {
            #[cfg(windows)]
            interfaces::outgoing(&socket, interface)?;
            socket.join_multicast_v4(&MDNS_GROUP, &interface)?;
            Ok(socket)
        });

        let (socket, multicast, fallback_reason) = match primary {
            Ok(socket) => (socket, true, None),
            Err(error) => {
                let reason = error.to_string();
                eprintln!(
                    "iWD Strike Counter : network event=mdns_bind_fallback interface={interface} port={MDNS_PORT} error={reason:?}"
                );
                let socket = UdpSocket::bind((interface, 0))?;
                #[cfg(windows)]
                interfaces::outgoing(&socket, interface)?;
                let mut fallback_reason = reason;
                #[cfg(target_os = "linux")]
                if let Err(error) = linux_socket::configure_fallback_socket(&socket, interface) {
                    eprintln!(
                        "iWD Strike Counter : network event=mdns_fallback_interface_error interface={interface} error={error}"
                    );
                    fallback_reason.push_str(&format!(
                        " ; configuration de l’interface du repli impossible : {error}"
                    ));
                }
                #[cfg(not(target_os = "linux"))]
                if let Err(error) = socket.join_multicast_v4(&MDNS_GROUP, &interface) {
                    eprintln!(
                        "iWD Strike Counter : network event=mdns_fallback_interface_error interface={interface} error={error}"
                    );
                    fallback_reason.push_str(&format!(
                        " ; configuration de l’interface du repli impossible : {error}"
                    ));
                }
                (socket, false, Some(fallback_reason))
            }
        };
        socket.set_read_timeout(Some(Duration::from_millis(250)))?;
        let local_addr = socket.local_addr()?;
        eprintln!(
            "iWD Strike Counter : network event=mdns_bound interface={interface} local={local_addr} multicast={multicast} fallback={}",
            fallback_reason.as_deref().unwrap_or("none")
        );
        Ok(Self {
            socket,
            multicast,
            local_addr,
            fallback_reason,
        })
    }

    pub fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self {
            socket: self.socket.try_clone()?,
            multicast: self.multicast,
            local_addr: self.local_addr,
            fallback_reason: self.fallback_reason.clone(),
        })
    }

    fn send_to(&self, packet: &[u8], target: SocketAddr) -> std::io::Result<()> {
        let result = self.socket.send_to(packet, target);
        match &result {
            Ok(sent) => eprintln!(
                "iWD Strike Counter : network event=mdns_send local={} target={target} bytes={sent}",
                self.local_addr
            ),
            Err(error) => eprintln!(
                "iWD Strike Counter : network event=mdns_send_error local={} target={target} error={error}",
                self.local_addr
            ),
        }
        result.map(|_| ())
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
            Ok((len, source)) => {
                eprintln!(
                    "iWD Strike Counter : network event=mdns_receive local={} source={source} bytes={len}",
                    self.local_addr
                );
                Ok(Some(ReceivedPacket {
                    bytes: buffer[..len].to_vec(),
                    source,
                }))
            }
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
// État HTTP V2 : chaque instance sert GET /state, les pairs interrogent en unicast
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StateResponse {
    pub protocol_version: u16,
    pub instance_id: String,
    pub pseudo: String,
    pub generation: u64,
    pub epoch: String,
    pub revision: u64,
    pub clicks: u64,
    pub clicks_per_hour: u64,
}

/// Instantané local explicitement fourni par le domaine V2. Aucune valeur V1
/// n'est convertie en métadonnées V2. Le domaine garantit que chaque delta et
/// chaque somme de suffixe restent dans `[-u64::MAX, u64::MAX]` ; la conversion
/// gardée ici refuse défensivement toute charge artificielle hors invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalState {
    pub generation: u64,
    pub epoch: String,
    pub revision: u64,
    pub clicks: u64,
    pub clicks_per_hour: u64,
}

impl LocalState {
    #[cfg(test)]
    pub fn new(
        generation: u64,
        epoch: String,
        revision: u64,
        clicks: u64,
        clicks_per_hour: u64,
    ) -> Self {
        Self {
            generation,
            epoch,
            revision,
            clicks,
            clicks_per_hour,
        }
    }

    pub fn from_domain(state: &DomainState) -> Result<Self, NetError> {
        let metadata = state.metadata();
        let counters = state.counters();
        let clicks_per_hour = state.rate().try_clicks_per_hour_u64().map_err(|error| {
            NetError::InvalidConfig(format!("taux V2 non transportable : {error}"))
        })?;
        Ok(Self {
            generation: metadata.generation,
            epoch: format!("{:032x}", metadata.epoch),
            revision: metadata.revision,
            clicks: counters.virtual_clicks,
            clicks_per_hour,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalIdentity {
    pub instance_id: String,
    pub pseudo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoPersistence {
    NotPersisted,
    Persisted,
    Unknown,
}

#[derive(Debug, thiserror::Error)]
#[error("{source}")]
pub struct PseudoUpdateError {
    #[source]
    pub source: NetError,
    pub identity: LocalIdentity,
    pub persistence: PseudoPersistence,
}

impl StateResponse {
    pub fn from_local(identity: &LocalIdentity, state: &LocalState) -> Result<Self, NetError> {
        let response = Self {
            protocol_version: PROTOCOL_VERSION,
            instance_id: identity.instance_id.clone(),
            pseudo: identity.pseudo.clone(),
            generation: state.generation,
            epoch: state.epoch.clone(),
            revision: state.revision,
            clicks: state.clicks,
            clicks_per_hour: state.clicks_per_hour,
        };
        validate_local_response(&response)?;
        Ok(response)
    }
}

fn epoch_problem(epoch: &str) -> Option<String> {
    if epoch.len() != 32
        || !epoch
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Some("epoch doit contenir 32 chiffres hexadécimaux minuscules".to_string());
    }
    if epoch.bytes().all(|byte| byte == b'0') {
        return Some("epoch ne peut pas être nul".to_string());
    }
    None
}

fn state_problem(response: &StateResponse) -> Option<String> {
    if response.protocol_version != PROTOCOL_VERSION {
        return Some(format!(
            "version protocole {} au lieu de {}",
            response.protocol_version, PROTOCOL_VERSION
        ));
    }
    if let Some(problem) = identity_problem(&response.instance_id, &response.pseudo) {
        return Some(problem);
    }
    epoch_problem(&response.epoch)
}

fn validate_state_response(response: &StateResponse) -> Result<(), NetError> {
    match state_problem(response) {
        Some(problem) => Err(NetError::InvalidHttp(problem)),
        None => Ok(()),
    }
}

fn validate_local_response(response: &StateResponse) -> Result<(), NetError> {
    match state_problem(response) {
        Some(problem) => Err(NetError::InvalidConfig(problem)),
        None => Ok(()),
    }
}

#[derive(Debug, Deserialize)]
struct VersionProbe {
    protocol_version: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateReply {
    Compatible(StateResponse),
    Incompatible { protocol_version: u16 },
}

/// Décode d'abord la version, puis seulement la charge V2 stricte. Un futur
/// build peut donc être diagnostiqué sans prétendre comprendre son schéma.
pub fn decode_state_body(body: &[u8]) -> Result<StateReply, NetError> {
    if body.len() > MAX_STATE_BODY_BYTES {
        return Err(NetError::InvalidHttp("corps JSON trop grand".to_string()));
    }
    let probe: VersionProbe = serde_json::from_slice(body)?;
    if probe.protocol_version != PROTOCOL_VERSION {
        return Ok(StateReply::Incompatible {
            protocol_version: probe.protocol_version,
        });
    }
    let response: StateResponse = serde_json::from_slice(body)?;
    validate_state_response(&response)?;
    Ok(StateReply::Compatible(response))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn read_request_head(stream: &mut TcpStream) -> Result<String, NetError> {
    let mut raw = Vec::with_capacity(1_024);
    let mut buffer = [0u8; 512];
    loop {
        if raw.len() >= MAX_HTTP_REQUEST_BYTES {
            return Err(NetError::InvalidHttp(
                "en-tête de requête trop long".to_string(),
            ));
        }
        let remaining = MAX_HTTP_REQUEST_BYTES - raw.len();
        let chunk = remaining.min(buffer.len());
        let len = stream.read(&mut buffer[..chunk])?;
        if len == 0 {
            break;
        }
        raw.extend_from_slice(&buffer[..len]);
        if find_bytes(&raw, b"\r\n\r\n").is_some() {
            break;
        }
    }

    let head_end = find_bytes(&raw, b"\r\n\r\n")
        .ok_or_else(|| NetError::InvalidHttp("en-tête incomplet".to_string()))?;
    if head_end + 4 != raw.len() {
        return Err(NetError::InvalidHttp(
            "corps de requête inattendu".to_string(),
        ));
    }
    String::from_utf8(raw[..head_end].to_vec())
        .map_err(|_| NetError::InvalidHttp("en-tête non UTF-8".to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HttpRequest {
    State,
    NotFound,
    MethodNotAllowed,
}

fn parse_http_request(head: &str) -> Result<HttpRequest, NetError> {
    let mut lines = head.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| NetError::InvalidHttp("ligne de requête absente".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| NetError::InvalidHttp("méthode absente".to_string()))?;
    let target = parts
        .next()
        .ok_or_else(|| NetError::InvalidHttp("cible absente".to_string()))?;
    let version = parts
        .next()
        .ok_or_else(|| NetError::InvalidHttp("version absente".to_string()))?;
    if parts.next().is_some() || !matches!(version, "HTTP/1.0" | "HTTP/1.1") {
        return Err(NetError::InvalidHttp(
            "ligne de requête invalide".to_string(),
        ));
    }

    let mut has_host = false;
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| NetError::InvalidHttp("en-tête invalide".to_string()))?;
        if name.is_empty() || name.trim() != name {
            return Err(NetError::InvalidHttp("nom d'en-tête invalide".to_string()));
        }
        if name.eq_ignore_ascii_case("host") {
            has_host = !value.trim().is_empty();
        } else if name.eq_ignore_ascii_case("content-length") && value.trim() != "0" {
            return Err(NetError::InvalidHttp(
                "corps de requête non autorisé".to_string(),
            ));
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(NetError::InvalidHttp(
                "transfert fragmenté non autorisé".to_string(),
            ));
        }
    }
    if !has_host {
        return Err(NetError::InvalidHttp("en-tête Host absent".to_string()));
    }

    if method != "GET" {
        return Ok(HttpRequest::MethodNotAllowed);
    }
    if target != "/state" {
        return Ok(HttpRequest::NotFound);
    }
    Ok(HttpRequest::State)
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.0 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let result = stream.write_all(response.as_bytes());
    match &result {
        Ok(()) => eprintln!(
            "iWD Strike Counter : network event=http_response status={status:?} bytes={}",
            response.len()
        ),
        Err(error) => eprintln!(
            "iWD Strike Counter : network event=http_response_error status={status:?} error={error}"
        ),
    }
    result
}

const MAX_CONSECUTIVE_DISCOVERY_ERRORS: u32 = 3;

/// Santé du runtime local, distincte de la présence des pairs. Les échecs de
/// polling d'un pair ne doivent jamais faire passer toute l'application hors
/// ligne. À l'inverse, une panne de découverte ou du serveur HTTP local bascule
/// le Classement sur la projection locale sans interrompre le comptage.
#[derive(Debug)]
struct RuntimeHealth {
    discovery_available: AtomicBool,
    server_available: AtomicBool,
}

impl RuntimeHealth {
    fn new() -> Self {
        Self {
            discovery_available: AtomicBool::new(true),
            server_available: AtomicBool::new(true),
        }
    }

    fn available(&self) -> bool {
        self.discovery_available.load(Ordering::Acquire)
            && self.server_available.load(Ordering::Acquire)
    }

    fn record_discovery_result(&self, succeeded: bool, consecutive_errors: &mut u32) {
        if succeeded {
            *consecutive_errors = 0;
            self.discovery_available.store(true, Ordering::Release);
            return;
        }
        *consecutive_errors = (*consecutive_errors).saturating_add(1);
        if *consecutive_errors >= MAX_CONSECUTIVE_DISCOVERY_ERRORS {
            self.discovery_available.store(false, Ordering::Release);
        }
    }

    fn server_stopped(&self) {
        self.server_available.store(false, Ordering::Release);
    }
}

pub struct StateServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl StateServer {
    /// Sert un instantané V2 explicite sur un port éphémère annoncé dans SRV.
    fn spawn(
        identity: Arc<Mutex<LocalIdentity>>,
        local: Arc<Mutex<LocalState>>,
        health: Arc<RuntimeHealth>,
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
                Ok((mut stream, peer)) => {
                    eprintln!("iWD Strike Counter : network event=http_accept peer={peer}");
                    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
                    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
                    let request =
                        read_request_head(&mut stream).and_then(|head| parse_http_request(&head));
                    match request {
                        Ok(HttpRequest::State) => {
                            let response = {
                                let identity = lock_unpoison(&identity).clone();
                                let local = lock_unpoison(&local).clone();
                                StateResponse::from_local(&identity, &local)
                            };
                            match response {
                                Ok(response) => match serde_json::to_string(&response) {
                                    Ok(body) => {
                                        let _ = write_http_response(
                                            &mut stream,
                                            "200 OK",
                                            "application/json",
                                            &body,
                                        );
                                    }
                                    Err(_) => {
                                        let _ = write_http_response(
                                            &mut stream,
                                            "500 Internal Server Error",
                                            "text/plain; charset=utf-8",
                                            "serialization error",
                                        );
                                    }
                                },
                                Err(_) => {
                                    let _ = write_http_response(
                                        &mut stream,
                                        "500 Internal Server Error",
                                        "text/plain; charset=utf-8",
                                        "invalid local state",
                                    );
                                }
                            }
                        }
                        Ok(HttpRequest::NotFound) => {
                            let _ = write_http_response(
                                &mut stream,
                                "404 Not Found",
                                "text/plain; charset=utf-8",
                                "not found",
                            );
                        }
                        Ok(HttpRequest::MethodNotAllowed) => {
                            let _ = write_http_response(
                                &mut stream,
                                "405 Method Not Allowed",
                                "text/plain; charset=utf-8",
                                "method not allowed",
                            );
                        }
                        Err(_) => {
                            let _ = write_http_response(
                                &mut stream,
                                "400 Bad Request",
                                "text/plain; charset=utf-8",
                                "bad request",
                            );
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                    continue;
                }
                Err(error) => {
                    eprintln!("iWD Strike Counter : serveur HTTP local arrêté : {error}");
                    health.server_stopped();
                    break;
                }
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

fn parse_http_response(raw: &[u8]) -> Result<StateReply, NetError> {
    if raw.len() > MAX_HTTP_RESPONSE_BYTES {
        return Err(NetError::InvalidHttp(
            "réponse HTTP trop grande".to_string(),
        ));
    }
    let head_end = find_bytes(raw, b"\r\n\r\n")
        .ok_or_else(|| NetError::InvalidHttp("en-tête de réponse absent".to_string()))?;
    let head = std::str::from_utf8(&raw[..head_end])
        .map_err(|_| NetError::InvalidHttp("en-tête non UTF-8".to_string()))?;
    let body = &raw[head_end + 4..];

    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .ok_or_else(|| NetError::InvalidHttp("statut absent".to_string()))?;
    let mut status_parts = status.splitn(3, ' ');
    let version = status_parts.next().unwrap_or_default();
    let code = status_parts.next().unwrap_or_default();
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1") || code != "200" {
        return Err(NetError::InvalidHttp(format!(
            "statut inattendu : {status}"
        )));
    }

    let mut content_length = None;
    let mut is_json = false;
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| NetError::InvalidHttp("en-tête invalide".to_string()))?;
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err(NetError::InvalidHttp("Content-Length dupliqué".to_string()));
            }
            content_length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| NetError::InvalidHttp("Content-Length invalide".to_string()))?,
            );
        } else if name.eq_ignore_ascii_case("content-type") {
            is_json = value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case("application/json");
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(NetError::InvalidHttp(
                "réponse fragmentée non autorisée".to_string(),
            ));
        }
    }

    let expected =
        content_length.ok_or_else(|| NetError::InvalidHttp("Content-Length absent".to_string()))?;
    if expected != body.len() {
        return Err(NetError::InvalidHttp(format!(
            "Content-Length {expected} pour {} octets",
            body.len()
        )));
    }
    if !is_json {
        return Err(NetError::InvalidHttp(
            "Content-Type JSON absent".to_string(),
        ));
    }

    decode_state_body(body)
}

/// Interroge le endpoint /state d'un pair en unicast.
pub fn fetch_state(addr: Ipv4Addr, port: u16, timeout: Duration) -> Result<StateReply, NetError> {
    let address = SocketAddr::V4(SocketAddrV4::new(addr, port));
    let mut stream = TcpStream::connect_timeout(&address, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    stream.write_all(b"GET /state HTTP/1.0\r\nHost: iwd-strike\r\nConnection: close\r\n\r\n")?;
    let mut raw = Vec::new();
    let read = stream
        .take((MAX_HTTP_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut raw)?;
    if read > MAX_HTTP_RESPONSE_BYTES {
        return Err(NetError::InvalidHttp(
            "réponse HTTP trop grande".to_string(),
        ));
    }
    parse_http_response(&raw)
}

/// Valide le repli manuel `IPv4:port` sans résoudre de nom ni accepter un port nul.
pub fn parse_manual_peer(value: &str) -> Result<(Ipv4Addr, u16), NetError> {
    let address = value.trim().parse::<SocketAddr>().map_err(|_| {
        NetError::ManualPeer("format attendu : IPv4:port, par exemple 192.168.1.20:43127".into())
    })?;
    let SocketAddr::V4(address) = address else {
        return Err(NetError::ManualPeer(
            "une adresse IPv4 est requise, pas une adresse IPv6".into(),
        ));
    };
    let addr = *address.ip();
    let port = address.port();
    if port == 0 {
        return Err(NetError::ManualPeer("le port doit être non nul".into()));
    }
    if addr.is_unspecified() || addr.is_multicast() || addr.is_broadcast() {
        return Err(NetError::ManualPeer(
            "l'adresse doit être une adresse IPv4 unicast".into(),
        ));
    }
    Ok((addr, port))
}

// ---------------------------------------------------------------------------
// Registre des pairs : attente, compatibilité, ordre des états et présence
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerStatus {
    Pending,
    Compatible,
    Incompatible,
}

#[derive(Debug, Clone)]
pub struct Peer {
    pub info: ServiceInfo,
    pub status: PeerStatus,
    pub state: Option<StateResponse>,
    pub missed_polls: u32,
    pub observed_version: u16,
    /// Un pair manuel reste interrogé même sans annonce mDNS ou après un goodbye.
    pub manual: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateOrdering {
    Initial,
    Newer,
    IdentityUpdated,
    Identical,
    Reset,
    Stale,
    Disordered,
}

fn is_pseudo_only_update(current: &StateResponse, candidate: &StateResponse) -> bool {
    current.instance_id == candidate.instance_id
        && current.protocol_version == candidate.protocol_version
        && current.generation == candidate.generation
        && current.epoch == candidate.epoch
        && current.revision == candidate.revision
        && current.clicks == candidate.clicks
        && current.clicks_per_hour == candidate.clicks_per_hour
        && current.pseudo != candidate.pseudo
}

fn compare_states(current: Option<&StateResponse>, candidate: &StateResponse) -> StateOrdering {
    let Some(current) = current else {
        return StateOrdering::Initial;
    };
    if candidate.epoch == current.epoch {
        if candidate.generation != current.generation {
            return StateOrdering::Disordered;
        }
        return match candidate.revision.cmp(&current.revision) {
            std::cmp::Ordering::Less => StateOrdering::Stale,
            std::cmp::Ordering::Greater => StateOrdering::Newer,
            std::cmp::Ordering::Equal if candidate == current => StateOrdering::Identical,
            // Le pseudo est une métadonnée d'identité réseau : sa commande validée
            // ne mute pas le domaine et ne consomme donc pas sa révision.
            std::cmp::Ordering::Equal if is_pseudo_only_update(current, candidate) => {
                StateOrdering::IdentityUpdated
            }
            std::cmp::Ordering::Equal => StateOrdering::Disordered,
        };
    }

    match candidate.generation.cmp(&current.generation) {
        std::cmp::Ordering::Greater if candidate.revision > current.revision => {
            StateOrdering::Reset
        }
        std::cmp::Ordering::Greater | std::cmp::Ordering::Equal => StateOrdering::Disordered,
        std::cmp::Ordering::Less => StateOrdering::Stale,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Résultat détaillé vérifié par les tests du protocole de polling.
pub enum PollOutcome {
    Accepted {
        arrived: bool,
        reconnected: bool,
        reset: bool,
    },
    Stale,
    Disordered,
    Incompatible {
        protocol_version: u16,
    },
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedPeer {
    pub instance_id: String,
    pub pseudo: String,
    pub clicks: u64,
    pub clicks_per_hour: u64,
    pub rank: usize,
    pub is_self: bool,
}

impl RankedPeer {
    pub fn local(state: &StateResponse) -> Self {
        Self {
            instance_id: state.instance_id.clone(),
            pseudo: state.pseudo.clone(),
            clicks: state.clicks,
            clicks_per_hour: state.clicks_per_hour,
            rank: 1,
            is_self: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompatiblePeer {
    pub instance_id: String,
    pub pseudo: String,
    pub protocol_version: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub rows: Vec<RankedPeer>,
    pub pending: usize,
    pub incompatible: Vec<IncompatiblePeer>,
}

#[derive(Debug, Default)]
pub struct PeerRegistry {
    peers: HashMap<String, Peer>, // clé : instance_id
    last_sync: Option<Instant>,
    retired: BTreeMap<String, StateResponse>,
    #[allow(dead_code)] // Compteur de diagnostic lu par les tests de découverte.
    duplicate_discoveries: u64,
}

impl PeerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn reset_discovery(&mut self) {
        let ids: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, peer)| !peer.manual)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.remove_peer(&id);
        }
        self.last_sync = None;
    }

    fn retire(&mut self, instance_id: String, state: StateResponse) {
        if let Some(previous) = self.retired.get_mut(&instance_id) {
            *previous = state;
            return;
        }
        if self.retired.len() >= MAX_DISCOVERY_RECORDS {
            if let Some(oldest) = self.retired.keys().next().cloned() {
                self.retired.remove(&oldest);
            }
        }
        self.retired.insert(instance_id, state);
    }

    fn remove_peer(&mut self, instance_id: &str) -> bool {
        let Some(peer) = self.peers.remove(instance_id) else {
            return false;
        };
        if let Some(state) = peer.state {
            self.retire(instance_id.to_string(), state);
        }
        true
    }

    /// Intègre la découverte mDNS. Les pairs incompatibles restent visibles
    /// pour le diagnostic, mais jamais dans le classement ni les cibles V2.
    pub fn apply_discovery(&mut self, update: DiscoveryUpdate, self_id: &str) -> Vec<String> {
        for info in update.discovered {
            if info.instance_id == self_id {
                continue;
            }
            let duplicate = self
                .peers
                .get(&info.instance_id)
                .is_some_and(|peer| peer.info.instance_name != info.instance_name);
            if duplicate {
                self.duplicate_discoveries = self.duplicate_discoveries.saturating_add(1);
                continue;
            }

            if let Some(peer) = self.peers.get_mut(&info.instance_id) {
                let was_incompatible = peer.status == PeerStatus::Incompatible;
                peer.info = info.clone();
                if info.protocol_version != PROTOCOL_VERSION {
                    peer.status = PeerStatus::Incompatible;
                    peer.observed_version = info.protocol_version;
                    peer.missed_polls = 0;
                } else if was_incompatible {
                    peer.status = PeerStatus::Pending;
                    peer.missed_polls = 0;
                }
            } else {
                let state = self.retired.get(&info.instance_id).cloned();
                let status = if info.protocol_version == PROTOCOL_VERSION {
                    PeerStatus::Pending
                } else {
                    PeerStatus::Incompatible
                };
                self.peers.insert(
                    info.instance_id.clone(),
                    Peer {
                        observed_version: info.protocol_version,
                        info,
                        status,
                        state,
                        missed_polls: 0,
                        manual: false,
                    },
                );
            }
        }

        let removed_ids: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, peer)| !peer.manual && update.removed.contains(&peer.info.instance_name))
            .map(|(instance_id, _)| instance_id.clone())
            .collect();
        let mut removed = Vec::with_capacity(removed_ids.len());
        for instance_id in removed_ids {
            if self.remove_peer(&instance_id) {
                removed.push(instance_id);
            }
        }
        removed
    }

    fn insert_manual(&mut self, info: ServiceInfo) {
        let instance_id = info.instance_id.clone();
        let previous_state = self
            .peers
            .get(&instance_id)
            .and_then(|peer| peer.state.clone());
        self.peers.insert(
            instance_id,
            Peer {
                observed_version: PROTOCOL_VERSION,
                info,
                status: PeerStatus::Pending,
                state: previous_state,
                missed_polls: 0,
                manual: true,
            },
        );
    }

    /// Applique une validation manuelle comme une transaction. Une réponse
    /// refusée restaure le pair précédent au lieu de le masquer ou de laisser
    /// une nouvelle entrée fantôme dans le registre.
    fn apply_manual_state(&mut self, info: ServiceInfo, state: StateResponse) -> PollOutcome {
        let instance_id = info.instance_id.clone();
        let previous = self.peers.get(&instance_id).cloned();
        self.insert_manual(info);
        let outcome = self.record_poll(&instance_id, Ok(StateReply::Compatible(state)));
        if matches!(
            outcome,
            PollOutcome::Disordered | PollOutcome::Failed | PollOutcome::Incompatible { .. }
        ) {
            match previous {
                Some(peer) => {
                    self.peers.insert(instance_id, peer);
                }
                None => {
                    self.peers.remove(&instance_id);
                }
            }
        }
        outcome
    }

    /// Photographie les cibles sans garder le verrou pendant les entrées/sorties réseau.
    pub fn polling_targets(&self) -> Vec<(String, Ipv4Addr, u16)> {
        let mut targets: Vec<_> = self
            .peers
            .values()
            .filter(|peer| {
                peer.manual
                    || (matches!(peer.status, PeerStatus::Pending | PeerStatus::Compatible)
                        && peer.info.protocol_version == PROTOCOL_VERSION)
            })
            .map(|peer| {
                (
                    peer.info.instance_id.clone(),
                    peer.info.addr,
                    peer.info.port,
                )
            })
            .collect();
        targets.sort_by(|first, second| first.0.cmp(&second.0));
        targets
    }

    /// Applique une réponse sans jamais laisser une ancienne révision écraser
    /// un état plus récent. Une réponse périmée prouve la présence mais ne fait
    /// pas avancer l'état et ne compte pas comme une panne réseau.
    pub fn record_poll(
        &mut self,
        instance_id: &str,
        result: Result<StateReply, NetError>,
    ) -> PollOutcome {
        let Some(peer) = self.peers.get_mut(instance_id) else {
            return PollOutcome::Failed;
        };
        match result {
            Err(_) => {
                peer.missed_polls = peer.missed_polls.saturating_add(1);
                PollOutcome::Failed
            }
            Ok(StateReply::Incompatible { protocol_version }) => {
                peer.status = PeerStatus::Incompatible;
                peer.observed_version = protocol_version;
                peer.missed_polls = 0;
                PollOutcome::Incompatible { protocol_version }
            }
            Ok(StateReply::Compatible(state)) => {
                if state.instance_id != instance_id || state.protocol_version != PROTOCOL_VERSION {
                    peer.missed_polls = peer.missed_polls.saturating_add(1);
                    return PollOutcome::Failed;
                }
                self.last_sync = Some(Instant::now());
                let ordering = compare_states(peer.state.as_ref(), &state);
                match ordering {
                    StateOrdering::Stale => {
                        peer.missed_polls = 0;
                        // Un ajout manuel conserve son dernier état validé même
                        // si la réponse est périmée. Pour un pair automatique,
                        // une reconnexion exige au contraire un état courant :
                        // l'ancienne réponse ne doit pas le rendre visible.
                        if peer.manual && peer.state.is_some() {
                            peer.status = PeerStatus::Compatible;
                            peer.info.protocol_version = PROTOCOL_VERSION;
                            peer.observed_version = PROTOCOL_VERSION;
                        }
                        PollOutcome::Stale
                    }
                    StateOrdering::Disordered => {
                        peer.missed_polls = 0;
                        PollOutcome::Disordered
                    }
                    StateOrdering::Initial
                    | StateOrdering::Newer
                    | StateOrdering::IdentityUpdated
                    | StateOrdering::Identical
                    | StateOrdering::Reset => {
                        let arrived = peer.status != PeerStatus::Compatible;
                        let reconnected = arrived && peer.state.is_some();
                        let reset = ordering == StateOrdering::Reset;
                        peer.info.pseudo = state.pseudo.clone();
                        peer.info.protocol_version = PROTOCOL_VERSION;
                        peer.observed_version = PROTOCOL_VERSION;
                        peer.state = Some(state);
                        peer.status = PeerStatus::Compatible;
                        peer.missed_polls = 0;
                        self.retired.remove(instance_id);
                        PollOutcome::Accepted {
                            arrived,
                            reconnected,
                            reset,
                        }
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub fn missed_polls(&self, instance_id: &str) -> u32 {
        self.peers
            .get(instance_id)
            .map_or(0, |peer| peer.missed_polls)
    }

    #[cfg(test)]
    pub fn peer(&self, instance_id: &str) -> Option<&Peer> {
        self.peers.get(instance_id)
    }

    #[cfg(test)]
    pub fn duplicate_discoveries(&self) -> u64 {
        self.duplicate_discoveries
    }

    /// Retire les pairs injoignables après trois échecs. Les métadonnées sont
    /// conservées sous forme de tombstone bornée pour filtrer une reconnexion.
    pub fn evict_unreachable(&mut self) -> Vec<String> {
        let expired: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, peer)| {
                !peer.manual
                    && peer.status != PeerStatus::Incompatible
                    && peer.missed_polls >= MAX_MISSED_POLLS
            })
            .map(|(instance_id, _)| instance_id.clone())
            .collect();
        let mut removed = Vec::with_capacity(expired.len());
        for instance_id in expired {
            if self.remove_peer(&instance_id) {
                removed.push(instance_id);
            }
        }
        removed
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.peers.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }

    pub fn manual_len(&self) -> usize {
        self.peers.values().filter(|peer| peer.manual).count()
    }

    /// Classement décroissant par total virtuel, départage stable par
    /// instance_id. Seuls les pairs ayant fourni un premier état V2 valide entrent.
    pub fn snapshot(&self, self_state: &StateResponse) -> Result<RegistrySnapshot, NetError> {
        self.snapshot_filtered(self_state, true)
    }

    /// En cas de découverte dégradée, conserve uniquement les pairs manuels
    /// validés au lieu d'afficher des pairs automatiques potentiellement périmés.
    pub fn manual_snapshot(
        &self,
        self_state: &StateResponse,
    ) -> Result<RegistrySnapshot, NetError> {
        self.snapshot_filtered(self_state, false)
    }

    fn snapshot_filtered(
        &self,
        self_state: &StateResponse,
        include_automatic: bool,
    ) -> Result<RegistrySnapshot, NetError> {
        validate_state_response(self_state)?;
        let mut rows: Vec<(String, String, u64, u64, bool)> = self
            .peers
            .values()
            .filter(|peer| {
                (include_automatic || peer.manual)
                    && peer.status == PeerStatus::Compatible
                    && peer.missed_polls < MAX_MISSED_POLLS
            })
            .filter_map(|peer| {
                peer.state.as_ref().map(|state| {
                    (
                        state.instance_id.clone(),
                        state.pseudo.clone(),
                        state.clicks,
                        state.clicks_per_hour,
                        false,
                    )
                })
            })
            .collect();
        rows.push((
            self_state.instance_id.clone(),
            self_state.pseudo.clone(),
            self_state.clicks,
            self_state.clicks_per_hour,
            true,
        ));
        rows.sort_by(|first, second| second.2.cmp(&first.2).then_with(|| first.0.cmp(&second.0)));
        let rows = rows
            .into_iter()
            .enumerate()
            .map(
                |(index, (instance_id, pseudo, clicks, clicks_per_hour, is_self))| RankedPeer {
                    instance_id,
                    pseudo,
                    clicks,
                    clicks_per_hour,
                    rank: index + 1,
                    is_self,
                },
            )
            .collect();

        let pending = self
            .peers
            .values()
            .filter(|peer| (include_automatic || peer.manual) && peer.status == PeerStatus::Pending)
            .count();
        let mut incompatible: Vec<IncompatiblePeer> = self
            .peers
            .values()
            .filter(|peer| {
                (include_automatic || peer.manual) && peer.status == PeerStatus::Incompatible
            })
            .map(|peer| IncompatiblePeer {
                instance_id: peer.info.instance_id.clone(),
                pseudo: peer.info.pseudo.clone(),
                protocol_version: peer.observed_version,
            })
            .collect();
        incompatible.sort_by(|first, second| first.instance_id.cmp(&second.instance_id));

        Ok(RegistrySnapshot {
            rows,
            pending,
            incompatible,
        })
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
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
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
#[serde(deny_unknown_fields)]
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
    if std::fs::metadata(&path)?.len() > MAX_CONFIG_BYTES {
        return Err(NetError::InvalidConfig(
            "fichier network.json trop grand".to_string(),
        ));
    }
    let raw = std::fs::read_to_string(path)?;
    let config: LocalConfig = serde_json::from_str(&raw)?;
    validate_local_identity(&config.instance_id, &config.pseudo)?;
    Ok(Some(config))
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), std::io::Error> {
    std::fs::File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), std::io::Error> {
    Ok(())
}

/// Écriture atomique vérifiée : fichier temporaire privé, `sync_all`, relecture,
/// renommage puis synchronisation du dossier sur Unix.
pub fn save_config(data_dir: &Path, config: &LocalConfig) -> Result<(), NetError> {
    validate_local_identity(&config.instance_id, &config.pseudo)?;
    std::fs::create_dir_all(data_dir)?;
    let raw = serde_json::to_string_pretty(config)?;
    let mut rng = rand::thread_rng();
    let suffix = generate_instance_id(&mut rng);
    let temporary = data_dir.join(format!(".network.{}.{suffix}.json.tmp", std::process::id()));

    let result = (|| -> Result<(), NetError> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(raw.as_bytes())?;
        file.sync_all()?;
        drop(file);

        let verified: LocalConfig = serde_json::from_str(&std::fs::read_to_string(&temporary)?)?;
        if &verified != config {
            return Err(NetError::InvalidConfig(
                "vérification après écriture discordante".to_string(),
            ));
        }
        std::fs::rename(&temporary, config_path(data_dir))?;
        sync_directory(data_dir)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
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

/// Identité strictement temporaire lorsque même `network.json` est indisponible.
/// L'IHM doit signaler que ses modifications ne seront pas persistées.
pub fn temporary_identity() -> LocalIdentity {
    let mut rng = rand::thread_rng();
    LocalIdentity {
        instance_id: generate_instance_id(&mut rng),
        pseudo: pick_first_launch_pseudo(&HashSet::new(), &mut rng),
    }
}

pub fn validate_identity(identity: &LocalIdentity, pseudo: &str) -> Result<(), NetError> {
    validate_local_identity(&identity.instance_id, pseudo)
}

/// Écrit un pseudo déjà validé sans remplacer l'identifiant d'instance ni
/// écraser une configuration appartenant à une autre identité.
fn write_validated_pseudo(
    data_dir: &Path,
    identity: &LocalIdentity,
    pseudo: &str,
) -> Result<LocalIdentity, NetError> {
    let mut config = load_config(data_dir)?.unwrap_or_else(|| LocalConfig {
        instance_id: identity.instance_id.clone(),
        pseudo: identity.pseudo.clone(),
    });
    if config.instance_id != identity.instance_id {
        return Err(NetError::InvalidConfig(
            "network.json appartient à une autre instance".to_string(),
        ));
    }
    config.pseudo = pseudo.to_string();
    save_config(data_dir, &config)?;
    Ok(LocalIdentity {
        instance_id: config.instance_id,
        pseudo: config.pseudo,
    })
}

/// Après une erreur d'écriture, seul le contenu relu du fichier permet de
/// distinguer un échec certain, une écriture malgré tout persistée et un état
/// incertain. Une configuration absente, illisible ou appartenant à une autre
/// instance ne permet pas de conclure.
fn classify_pseudo_failure(
    data_dir: &Path,
    current: &LocalIdentity,
    requested_pseudo: &str,
    source: NetError,
) -> PseudoUpdateError {
    match load_config(data_dir) {
        Ok(Some(config)) if config.instance_id == current.instance_id => {
            let persistence = if config.pseudo == requested_pseudo {
                PseudoPersistence::Persisted
            } else {
                PseudoPersistence::NotPersisted
            };
            PseudoUpdateError {
                source,
                identity: LocalIdentity {
                    instance_id: config.instance_id,
                    pseudo: config.pseudo,
                },
                persistence,
            }
        }
        Ok(Some(_)) | Ok(None) | Err(_) => PseudoUpdateError {
            source,
            identity: current.clone(),
            persistence: PseudoPersistence::Unknown,
        },
    }
}

fn validate_pseudo_update(identity: &LocalIdentity, pseudo: &str) -> Result<(), PseudoUpdateError> {
    validate_local_identity(&identity.instance_id, pseudo).map_err(|source| PseudoUpdateError {
        source,
        identity: identity.clone(),
        persistence: PseudoPersistence::NotPersisted,
    })
}

/// Persiste un pseudo hors ligne. L'écriture et sa relecture de contrôle sont
/// synchrones ; cette limite du thread IHM devra être mesurée au lot 6.
pub fn persist_offline_pseudo(
    data_dir: &Path,
    identity: &LocalIdentity,
    pseudo: &str,
) -> Result<LocalIdentity, PseudoUpdateError> {
    validate_pseudo_update(identity, pseudo)?;
    match write_validated_pseudo(data_dir, identity, pseudo) {
        Ok(identity) => Ok(identity),
        Err(source) => Err(classify_pseudo_failure(data_dir, identity, pseudo, source)),
    }
}

fn persist_pseudo(
    data_dir: &Path,
    identity: &Arc<Mutex<LocalIdentity>>,
    service: &Arc<Mutex<LocalService>>,
    pseudo: &str,
) -> Result<LocalIdentity, PseudoUpdateError> {
    let current = lock_unpoison(identity).clone();
    validate_pseudo_update(&current, pseudo)?;
    match write_validated_pseudo(data_dir, &current, pseudo) {
        Ok(updated) => {
            // Le fichier est durable avant toute modification de l'identité
            // annoncée. Même un pseudo inchangé est réécrit afin qu'une nouvelle
            // tentative puisse vérifier le fichier et réparer une annonce précédente.
            lock_unpoison(identity).pseudo = updated.pseudo.clone();
            lock_unpoison(service).pseudo = updated.pseudo.clone();
            Ok(updated)
        }
        Err(source) => {
            let error = classify_pseudo_failure(data_dir, &current, pseudo, source);
            if error.persistence != PseudoPersistence::Unknown {
                // La relecture a identifié une configuration de la même instance.
                // Aligner la mémoire sur le fichier, notamment si le pseudo demandé
                // est malgré tout persisté après une erreur de renommage/synchronisation.
                lock_unpoison(identity).pseudo = error.identity.pseudo.clone();
                lock_unpoison(service).pseudo = error.identity.pseudo.clone();
            }
            Err(error)
        }
    }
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
    let mut cache = DiscoveryCache::default();
    while started.elapsed() < duration {
        match socket.receive() {
            Ok(Some(records)) => {
                for info in cache.apply_records(&records, Instant::now()).discovered {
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

pub const fn poll_interval(panel_open: bool) -> Duration {
    if panel_open {
        POLL_INTERVAL_PANEL_OPEN
    } else {
        POLL_INTERVAL_PANEL_CLOSED
    }
}

/// Temps d'attente restant pour conserver un rythme début-à-début, sans
/// backoff exponentiel. Un polling déjà en retard enchaîne immédiatement.
pub fn remaining_poll_interval(elapsed: Duration, panel_open: bool) -> Duration {
    poll_interval(panel_open).saturating_sub(elapsed)
}

fn announce_shared(
    socket: &DiscoverySocket,
    service: &Arc<Mutex<LocalService>>,
    ttl: u32,
) -> std::io::Result<()> {
    let service = lock_unpoison(service).clone();
    socket.announce(&service, ttl)
}

fn announce_shared_to(
    socket: &DiscoverySocket,
    service: &Arc<Mutex<LocalService>>,
    ttl: u32,
    target: SocketAddr,
) -> std::io::Result<()> {
    let service = lock_unpoison(service).clone();
    socket.announce_to(&service, ttl, target)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryMode {
    Multicast,
    UnicastFallback,
    Offline,
}

impl DiscoveryMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Multicast => "mDNS multicast sur le port 5353",
            Self::UnicastFallback => "Repli mDNS unicast sur port éphémère",
            Self::Offline => "Réseau arrêté",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkDiagnostic {
    pub local_addr: Ipv4Addr,
    pub local_port: u16,
    pub mdns_local: Option<SocketAddr>,
    pub mode: DiscoveryMode,
    pub available: bool,
    pub fallback_reason: Option<String>,
    pub manual_peers: usize,
    pub interfaces: Vec<Ipv4Addr>,
    pub preferred: Option<Ipv4Addr>,
    pub sync_age: Option<u64>,
}

struct Link {
    socket: Option<DiscoverySocket>,
    interfaces: Vec<Ipv4Addr>,
    preferred: Option<Ipv4Addr>,
    changed: bool,
}

/// Possède les threads et les sockets. Sa fermeture envoie le goodbye mDNS puis
/// arrête le serveur HTTP ; le `Drop` garantit ce nettoyage à la sortie d'eframe.
pub struct NetworkHandle {
    data_dir: PathBuf,
    shutdown: Arc<AtomicBool>,
    panel_open: Arc<AtomicBool>,
    health: Arc<RuntimeHealth>,
    discovery: Option<JoinHandle<()>>,
    polling: Option<JoinHandle<()>>,
    link: Arc<Mutex<Link>>,
    service: Arc<Mutex<LocalService>>,
    server: Option<StateServer>,
    registry: Arc<Mutex<PeerRegistry>>,
    identity: Arc<Mutex<LocalIdentity>>,
    local: Arc<Mutex<LocalState>>,
}

impl NetworkHandle {
    pub fn spawn(data_dir: &Path, local: Arc<Mutex<LocalState>>) -> Result<Self, NetError> {
        let interfaces = interfaces::candidates();
        let interface = interfaces::choose(&interfaces, None, None);
        let socket = DiscoverySocket::bind(interface)?;
        let config = match load_config(data_dir)? {
            Some(config) => config,
            None => {
                let taken = match listen_for_pseudos(&socket, FIRST_LAUNCH_LISTEN) {
                    Ok(taken) => taken,
                    Err(error) => {
                        eprintln!("iWD Strike Counter : écoute initiale mDNS impossible : {error}");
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
        let health = Arc::new(RuntimeHealth::new());
        let server = StateServer::spawn(
            Arc::clone(&identity),
            Arc::clone(&local),
            Arc::clone(&health),
        )?;
        let service = Arc::new(Mutex::new(local_service(&config, interface, server.port())));
        let registry = Arc::new(Mutex::new(PeerRegistry::new()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let panel_open = Arc::new(AtomicBool::new(false));

        let link = Arc::new(Mutex::new(Link {
            socket: Some(socket.try_clone()?),
            interfaces,
            preferred: None,
            changed: false,
        }));
        let discovery = spawn_discovery(
            socket,
            Arc::clone(&link),
            Arc::clone(&service),
            config.instance_id.clone(),
            Arc::clone(&registry),
            Arc::clone(&shutdown),
            Arc::clone(&health),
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
                return Err(NetError::Io(error));
            }
        };

        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            shutdown,
            panel_open,
            health,
            discovery: Some(discovery),
            polling: Some(polling),
            link,
            service,
            server: Some(server),
            registry,
            identity,
            local,
        })
    }

    /// Indique si la découverte et le serveur HTTP local sont encore sains.
    /// La découverte peut se rétablir après une erreur transitoire. En revanche,
    /// une erreur fatale de `accept` arrête le serveur HTTP : le mode local prend
    /// alors le relais, sans tentative de recréation du socket dans ce runtime.
    pub fn is_available(&self) -> bool {
        !self.shutdown.load(Ordering::Acquire)
            && self.health.available()
            && !lock_unpoison(&self.service).addr.is_loopback()
    }

    /// Instantané pour l'IHM, joueur local inclus. Si la découverte est
    /// dégradée, les pairs automatiques sont exclus et les pairs manuels
    /// validés restent exploitables.
    pub fn registry_snapshot(&self) -> Result<RegistrySnapshot, NetError> {
        if self.shutdown.load(Ordering::Acquire) {
            return Err(NetError::InvalidConfig("runtime réseau arrêté".to_string()));
        }
        let self_state = {
            let identity = lock_unpoison(&self.identity).clone();
            let local = lock_unpoison(&self.local).clone();
            StateResponse::from_local(&identity, &local)?
        };
        let registry = lock_unpoison(&self.registry);
        if self.is_available() {
            registry.snapshot(&self_state)
        } else {
            registry.manual_snapshot(&self_state)
        }
    }

    pub fn has_manual_peers(&self) -> bool {
        !self.shutdown.load(Ordering::Acquire) && lock_unpoison(&self.registry).manual_len() > 0
    }

    pub fn identity(&self) -> LocalIdentity {
        lock_unpoison(&self.identity).clone()
    }

    pub fn select_interface(&self, preferred: Option<Ipv4Addr>) {
        let mut link = lock_unpoison(&self.link);
        link.preferred = preferred;
        link.changed = true;
    }

    pub fn diagnostic(&self) -> NetworkDiagnostic {
        let service = lock_unpoison(&self.service).clone();
        let manual_peers = lock_unpoison(&self.registry).manual_len();
        let sync_age = lock_unpoison(&self.registry)
            .last_sync
            .map(|time| time.elapsed().as_secs());
        let link = lock_unpoison(&self.link);
        let (mode, mdns_local, fallback_reason) = match link.socket.as_ref() {
            _ if service.addr.is_loopback() => (DiscoveryMode::Offline, None, None),
            Some(socket) if socket.multicast => {
                (DiscoveryMode::Multicast, Some(socket.local_addr), None)
            }
            Some(socket) => (
                DiscoveryMode::UnicastFallback,
                Some(socket.local_addr),
                socket.fallback_reason.clone(),
            ),
            None => (DiscoveryMode::Offline, None, None),
        };
        NetworkDiagnostic {
            local_addr: service.addr,
            local_port: service.port,
            mdns_local,
            mode,
            available: self.is_available(),
            fallback_reason,
            manual_peers,
            interfaces: link.interfaces.clone(),
            preferred: link.preferred,
            sync_age,
        }
    }

    /// Ajoute un pair après une validation HTTP complète de son identité V2.
    /// Aucune donnée reçue ne mute le domaine local.
    pub fn add_manual_peer(&self, value: &str) -> Result<String, NetError> {
        let (addr, port) = parse_manual_peer(value)?;
        let self_id = lock_unpoison(&self.identity).instance_id.clone();
        let reply = fetch_state(addr, port, HTTP_TIMEOUT)?;
        let state = match reply {
            StateReply::Compatible(state) => state,
            StateReply::Incompatible { protocol_version } => {
                return Err(NetError::ManualPeer(format!(
                    "protocole v{protocol_version} incompatible avec v{PROTOCOL_VERSION}"
                )));
            }
        };
        if state.instance_id == self_id {
            return Err(NetError::ManualPeer(
                "cette adresse correspond à la présente instance".into(),
            ));
        }

        let instance_id = state.instance_id.clone();
        let pseudo = state.pseudo.clone();
        let info = ServiceInfo {
            instance_id: instance_id.clone(),
            pseudo: pseudo.clone(),
            protocol_version: state.protocol_version,
            instance_name: format!("{instance_id}.{SERVICE_TYPE}"),
            host_name: format!("iwd-{instance_id}.local."),
            addr,
            port,
        };
        let outcome = lock_unpoison(&self.registry).apply_manual_state(info, state);
        eprintln!(
            "iWD Strike Counter : network event=manual_peer instance={instance_id} addr={addr} port={port} outcome={outcome:?}"
        );
        match outcome {
            PollOutcome::Accepted { .. } | PollOutcome::Stale => Ok(pseudo),
            PollOutcome::Disordered => Err(NetError::ManualPeer(
                "un état local plus récent ou incohérent est déjà connu pour cette instance".into(),
            )),
            PollOutcome::Failed | PollOutcome::Incompatible { .. } => Err(NetError::ManualPeer(
                "la validation du pair a échoué".into(),
            )),
        }
    }

    /// Persiste d'abord le pseudo, puis met à jour l'identité et envoie une
    /// nouvelle annonce. Toute erreur postérieure à l'écriture est explicitement
    /// marquée `Persisted` ; les annonces périodiques pourront alors prendre le relais.
    pub fn set_pseudo(&mut self, pseudo: &str) -> Result<LocalIdentity, PseudoUpdateError> {
        // Même si le pseudo est déjà persisté, une nouvelle tentative doit
        // pouvoir vérifier le fichier et renvoyer l'annonce après un échec réseau.
        let identity = persist_pseudo(&self.data_dir, &self.identity, &self.service, pseudo)?;
        let link = lock_unpoison(&self.link);
        let Some(socket) = link.socket.as_ref() else {
            return Err(PseudoUpdateError {
                source: NetError::InvalidConfig("runtime réseau arrêté".to_string()),
                identity,
                persistence: PseudoPersistence::Persisted,
            });
        };
        if let Err(source) = announce_shared(socket, &self.service, ANNOUNCE_TTL) {
            return Err(PseudoUpdateError {
                source: NetError::Io(source),
                identity,
                persistence: PseudoPersistence::Persisted,
            });
        }
        if let Some(handle) = self.discovery.as_ref() {
            handle.thread().unpark();
        }
        Ok(identity)
    }

    /// À appeler par l'IHM lorsque le panneau Classement change de visibilité.
    pub fn set_panel_open(&self, open: bool) {
        // Les animations peuvent redessiner le widget à 60 Hz. Seule
        // l'ouverture demande un sondage immédiat, la fermeture reprend
        // le rythme lent au prochain réveil déjà programmé.
        if !ranking_just_opened(&self.panel_open, open) {
            return;
        }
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
        if let Some(socket) = lock_unpoison(&self.link).socket.take() {
            if let Err(error) = announce_shared(&socket, &self.service, 0) {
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
    mut socket: DiscoverySocket,
    link: Arc<Mutex<Link>>,
    service: Arc<Mutex<LocalService>>,
    self_id: String,
    registry: Arc<Mutex<PeerRegistry>>,
    shutdown: Arc<AtomicBool>,
    health: Arc<RuntimeHealth>,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("iwd-mdns".into())
        .spawn(move || {
            let mut cache = DiscoveryCache::default();
            let mut consecutive_errors = 0;
            let mut record_success = |succeeded: bool| {
                health.record_discovery_result(succeeded, &mut consecutive_errors);
            };

            let result = announce_shared(&socket, &service, ANNOUNCE_TTL);
            if let Err(error) = &result {
                eprintln!("iWD Strike Counter : annonce mDNS impossible : {error}");
            }
            record_success(result.is_ok());
            let result = socket.query();
            if let Err(error) = &result {
                eprintln!("iWD Strike Counter : requête mDNS impossible : {error}");
            }
            record_success(result.is_ok());

            let mut last_announce = Instant::now();
            let mut last_query = last_announce;
            let mut query_interval = if socket.multicast {
                MULTICAST_QUERY_INTERVAL
            } else {
                FALLBACK_QUERY_INTERVAL
            };

            let mut last_scan = None;
            let mut last_probe = None;
            let mut confirmed = None;
            while !shutdown.load(Ordering::Acquire) {
                let forced = std::mem::take(&mut lock_unpoison(&link).changed);
                if forced || last_scan.map_or(true, |t: Instant| t.elapsed().as_secs() >= 3) {
                    last_scan = Some(Instant::now());
                    let items = interfaces::candidates();
                    let current = lock_unpoison(&service).addr;
                    let (preferred, changed) = {
                        let mut state = lock_unpoison(&link);
                        let changed = state.interfaces != items;
                        state.interfaces.clone_from(&items);
                        (state.preferred, changed)
                    };
                    let connected = lock_unpoison(&registry).peers.values().any(|peer| {
                        !peer.manual
                            && peer.status == PeerStatus::Compatible
                            && peer.missed_polls == 0
                    });
                    if connected && items.contains(&current) {
                        confirmed = Some(current);
                    } else if items.len() > 1
                        && !preferred.is_some_and(|ip| items.contains(&ip))
                        && (forced
                            || changed
                            || last_probe.map_or(true, |t: Instant| t.elapsed().as_secs() >= 12))
                    {
                        last_probe = Some(Instant::now());
                        confirmed = interfaces::probe(&items, &self_id);
                    } else if items.len() < 2 {
                        confirmed = None;
                    }
                    let next = interfaces::choose(&items, preferred, confirmed);
                    if next != current {
                        let replacement = DiscoverySocket::bind(next)
                            .and_then(|new| new.try_clone().map(|copy| (new, copy)));
                        match replacement {
                            Ok((new, copy)) => {
                                {
                                    let mut state = lock_unpoison(&link);
                                    let _ = announce_shared(&socket, &service, 0);
                                    state.socket = Some(copy);
                                    lock_unpoison(&service).addr = next;
                                }
                                socket = new;
                                cache = DiscoveryCache::default();
                                lock_unpoison(&registry).reset_discovery();
                                query_interval = if socket.multicast {
                                    MULTICAST_QUERY_INTERVAL
                                } else {
                                    FALLBACK_QUERY_INTERVAL
                                };
                                record_success(socket.query().is_ok());
                                record_success(
                                    announce_shared(&socket, &service, ANNOUNCE_TTL).is_ok(),
                                );
                                last_query = Instant::now();
                                last_announce = last_query;
                            }
                            Err(error) => {
                                eprintln!(
                                    "iWD Strike Counter : interface {next} indisponible : {error}"
                                );
                                record_success(false);
                            }
                        }
                    }
                }
                let now = Instant::now();
                if now.duration_since(last_announce) >= ANNOUNCE_INTERVAL {
                    let result = announce_shared(&socket, &service, ANNOUNCE_TTL);
                    if let Err(error) = &result {
                        eprintln!("iWD Strike Counter : annonce mDNS impossible : {error}");
                    }
                    record_success(result.is_ok());
                    last_announce = now;
                }
                if now.duration_since(last_query) >= query_interval {
                    let result = socket.query();
                    if let Err(error) = &result {
                        eprintln!("iWD Strike Counter : requête mDNS impossible : {error}");
                    }
                    record_success(result.is_ok());
                    last_query = now;
                }

                match socket.receive_packet() {
                    Ok(Some(packet)) => {
                        record_success(true);
                        match service_query_response(&packet.bytes) {
                            Ok(Some(response)) => {
                                let unicast = response == QueryResponse::Unicast
                                    || packet.source.port() != MDNS_PORT;
                                let result = if unicast {
                                    announce_shared_to(
                                        &socket,
                                        &service,
                                        ANNOUNCE_TTL,
                                        packet.source,
                                    )
                                } else {
                                    announce_shared(&socket, &service, ANNOUNCE_TTL)
                                };
                                if let Err(error) = &result {
                                    eprintln!(
                                        "iWD Strike Counter : réponse mDNS impossible : {error}"
                                    );
                                }
                                record_success(result.is_ok());
                            }
                            Ok(None) => {}
                            Err(error) => eprintln!(
                                "iWD Strike Counter : network event=mdns_query_error source={} error={error}",
                                packet.source
                            ),
                        }
                        match parse_packet(&packet.bytes) {
                            Ok(records) => {
                                let update = cache.apply_records(&records, Instant::now());
                                eprintln!(
                                    "iWD Strike Counter : network event=mdns_records source={} records={} discovered={} removed={}",
                                    packet.source,
                                    records.len(),
                                    update.discovered.len(),
                                    update.removed.len()
                                );
                                lock_unpoison(&registry).apply_discovery(update, &self_id);
                            }
                            Err(error) => eprintln!(
                                "iWD Strike Counter : network event=mdns_parse_error source={} error={error}",
                                packet.source
                            ),
                        }
                    }
                    Ok(None) => {
                        let update = cache.apply_records(&[], Instant::now());
                        lock_unpoison(&registry).apply_discovery(update, &self_id);
                    }
                    Err(error) => {
                        eprintln!("iWD Strike Counter : réception mDNS impossible : {error}");
                        record_success(false);
                        thread::sleep(Duration::from_millis(250));
                    }
                }
            }
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PollingTarget {
    instance_id: String,
    addr: Ipv4Addr,
    port: u16,
}

fn poll_targets(targets: Vec<PollingTarget>) -> Vec<(String, Result<StateReply, NetError>)> {
    let mut results = Vec::with_capacity(targets.len());
    for chunk in targets.chunks(MAX_CONCURRENT_POLLS) {
        let mut chunk_results = thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|target| {
                    let target = target.clone();
                    let instance_id = target.instance_id.clone();
                    let addr = target.addr;
                    let port = target.port;
                    let handle = scope.spawn(move || fetch_state(addr, port, HTTP_TIMEOUT));
                    (instance_id, addr, port, handle)
                })
                .collect();

            handles
                .into_iter()
                .map(|(instance_id, addr, port, handle)| {
                    let result = handle.join().unwrap_or_else(|_| {
                        Err(NetError::InvalidHttp(
                            "thread de polling interrompu".to_string(),
                        ))
                    });
                    let outcome = match &result {
                        Ok(StateReply::Compatible(state)) => {
                            format!("compatible revision={}", state.revision)
                        }
                        Ok(StateReply::Incompatible { protocol_version }) => {
                            format!("incompatible v{protocol_version}")
                        }
                        Err(error) => format!("error={error}"),
                    };
                    eprintln!(
                        "iWD Strike Counter : network event=http_poll instance={instance_id} addr={addr} port={port} outcome={outcome}"
                    );
                    (instance_id, result)
                })
                .collect::<Vec<_>>()
        });
        results.append(&mut chunk_results);
    }
    results
}

fn ranking_just_opened(panel_open: &AtomicBool, open: bool) -> bool {
    if panel_open.load(Ordering::Acquire) == open {
        return false;
    }
    !panel_open.swap(open, Ordering::AcqRel) && open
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
                let started = Instant::now();
                let targets: Vec<PollingTarget> = lock_unpoison(&registry)
                    .polling_targets()
                    .into_iter()
                    .map(|(instance_id, addr, port)| PollingTarget {
                        instance_id,
                        addr,
                        port,
                    })
                    .collect();

                for (instance_id, result) in poll_targets(targets) {
                    if shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    lock_unpoison(&registry).record_poll(&instance_id, result);
                }
                lock_unpoison(&registry).evict_unreachable();
                if shutdown.load(Ordering::Acquire) {
                    break;
                }

                // Pas de backoff exponentiel : les cibles validées sont 5 s
                // panneau fermé et 1 s ouvert, mesurées du début au début.
                // Unpark déclenche un poll immédiat.
                let panel_open = panel_open.load(Ordering::Acquire);
                thread::park_timeout(remaining_poll_interval(started.elapsed(), panel_open));
            }
        })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rate::RateTime;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn epoch(value: u128) -> String {
        format!("{value:032x}")
    }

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

    fn service_info(service: &LocalService) -> ServiceInfo {
        ServiceInfo {
            instance_id: service.instance_id.clone(),
            pseudo: service.pseudo.clone(),
            protocol_version: PROTOCOL_VERSION,
            instance_name: service.instance_name.clone(),
            host_name: service.host_name.clone(),
            addr: service.addr,
            port: service.port,
        }
    }

    fn state_with_metadata(
        instance_id: &str,
        pseudo: &str,
        clicks: u64,
        generation: u64,
        epoch_value: u128,
        revision: u64,
        clicks_per_hour: u64,
    ) -> StateResponse {
        StateResponse {
            protocol_version: PROTOCOL_VERSION,
            instance_id: instance_id.to_string(),
            pseudo: pseudo.to_string(),
            generation,
            epoch: epoch(epoch_value),
            revision,
            clicks,
            clicks_per_hour,
        }
    }

    fn state(instance_id: &str, pseudo: &str, clicks: u64) -> StateResponse {
        state_with_metadata(instance_id, pseudo, clicks, 1, 1, 1, 7)
    }

    fn reply(state: StateResponse) -> Result<StateReply, NetError> {
        Ok(StateReply::Compatible(state))
    }

    fn compatible(reply: StateReply) -> StateResponse {
        match reply {
            StateReply::Compatible(state) => state,
            StateReply::Incompatible { protocol_version } => {
                panic!("version inattendue : {protocol_version}")
            }
        }
    }

    fn discover(registry: &mut PeerRegistry, service: &LocalService) {
        let packet = build_announcement(service, ANNOUNCE_TTL);
        let records = parse_packet(&packet).unwrap();
        registry.apply_discovery(aggregate_records(&records), "self");
    }

    fn discover_info(registry: &mut PeerRegistry, info: ServiceInfo) {
        registry.apply_discovery(
            DiscoveryUpdate {
                discovered: vec![info],
                removed: Vec::new(),
            },
            "self",
        );
    }

    fn snapshot(registry: &PeerRegistry, self_clicks: u64) -> RegistrySnapshot {
        registry
            .snapshot(&state("self", "Moi", self_clicks))
            .unwrap()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("iwd-net-test-{tag}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn runtime_health_degrades_after_three_discovery_errors_and_recovers() {
        let health = RuntimeHealth::new();
        let mut errors = 0;
        assert!(health.available());

        health.record_discovery_result(false, &mut errors);
        health.record_discovery_result(false, &mut errors);
        assert_eq!(errors, 2);
        assert!(health.available());

        health.record_discovery_result(false, &mut errors);
        assert_eq!(errors, MAX_CONSECUTIVE_DISCOVERY_ERRORS);
        assert!(!health.available());

        health.record_discovery_result(true, &mut errors);
        assert_eq!(errors, 0);
        assert!(health.available());

        health.server_stopped();
        assert!(!health.available());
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
    fn state_contract_roundtrip_has_exact_v2_fields() {
        let expected = state_with_metadata("peer-1", "Alice", 42, 3, 7, 9, 11);
        let body = serde_json::to_vec(&expected).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "clicks",
                "clicks_per_hour",
                "epoch",
                "generation",
                "instance_id",
                "protocol_version",
                "pseudo",
                "revision"
            ]
        );
        assert_eq!(
            decode_state_body(&body).unwrap(),
            StateReply::Compatible(expected)
        );
    }

    #[test]
    fn state_contract_rejects_forbidden_fields_and_duplicates() {
        let state = state("peer-1", "Alice", 42);
        for forbidden in ["real", "counters", "deltas", "history", "inventory", "rate"] {
            let mut value = serde_json::to_value(&state).unwrap();
            value
                .as_object_mut()
                .unwrap()
                .insert(forbidden.to_string(), serde_json::Value::Null);
            assert!(decode_state_body(&serde_json::to_vec(&value).unwrap()).is_err());
        }

        let duplicate = format!(
            "{{\"protocol_version\":2,\"instance_id\":\"peer-1\",\"pseudo\":\"Alice\",\"generation\":1,\"epoch\":\"{}\",\"revision\":1,\"clicks\":1,\"clicks\":2,\"clicks_per_hour\":0}}",
            epoch(1)
        );
        assert!(decode_state_body(duplicate.as_bytes()).is_err());
    }

    #[test]
    fn version_is_decoded_before_v2_validation() {
        assert_eq!(
            decode_state_body(br#"{"protocol_version":3,"future":"anything"}"#).unwrap(),
            StateReply::Incompatible {
                protocol_version: 3
            }
        );
        assert!(decode_state_body(br#"{"pseudo":"Alice"}"#).is_err());
        assert!(decode_state_body(br#"{"protocol_version":2,"protocol_version":2}"#).is_err());
    }

    #[test]
    fn invalid_epoch_and_identity_are_rejected() {
        for invalid_epoch in [
            String::new(),
            "0".repeat(32),
            "A".repeat(32),
            "1".repeat(31),
        ] {
            let mut state = state("peer-1", "Alice", 1);
            state.epoch = invalid_epoch;
            let body = serde_json::to_vec(&state).unwrap();
            assert!(decode_state_body(&body).is_err());
        }
        let mut invalid_pseudo = state("peer-1", "Alice\n", 1);
        invalid_pseudo.pseudo = "Alice\n".to_string();
        assert!(validate_state_response(&invalid_pseudo).is_err());
        let mut invalid_instance = state("peer-1", "Alice", 1);
        invalid_instance.instance_id = "a".repeat(60);
        assert!(validate_state_response(&invalid_instance).is_err());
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
    fn pending_peer_waits_for_first_valid_state() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        let before = snapshot(&registry, 0);
        assert_eq!(before.rows.len(), 1);
        assert!(before.rows[0].is_self);
        assert_eq!(before.pending, 1);

        let outcome = registry.record_poll("peer-1", reply(state("peer-1", "Alice", 12)));
        assert_eq!(
            outcome,
            PollOutcome::Accepted {
                arrived: true,
                reconnected: false,
                reset: false
            }
        );
        let after = snapshot(&registry, 0);
        assert_eq!(after.rows.len(), 2);
        assert_eq!(after.pending, 0);
        assert_eq!(after.rows[0].clicks_per_hour, 7);
    }

    #[test]
    fn incompatible_versions_are_isolated_with_diagnostic() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        let mut info = service_info(&service);
        info.protocol_version = 3;
        discover_info(&mut registry, info.clone());
        let before = snapshot(&registry, 0);
        assert_eq!(before.rows.len(), 1);
        assert_eq!(before.incompatible.len(), 1);
        assert_eq!(before.incompatible[0].protocol_version, 3);
        assert!(registry.polling_targets().is_empty());

        info.protocol_version = PROTOCOL_VERSION;
        discover_info(&mut registry, info);
        assert_eq!(registry.polling_targets().len(), 1);
        assert_eq!(registry.peer("peer-1").unwrap().status, PeerStatus::Pending);
    }

    #[test]
    fn http_incompatible_reply_is_isolated() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        let outcome = registry.record_poll(
            "peer-1",
            Ok(StateReply::Incompatible {
                protocol_version: 9,
            }),
        );
        assert_eq!(
            outcome,
            PollOutcome::Incompatible {
                protocol_version: 9
            }
        );
        let snapshot = snapshot(&registry, 0);
        assert_eq!(snapshot.rows.len(), 1);
        assert_eq!(snapshot.incompatible[0].protocol_version, 9);
    }

    #[test]
    fn stale_and_disordered_responses_are_rejected() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        let current = state_with_metadata("peer-1", "Alice", 100, 1, 1, 5, 10);
        registry.record_poll("peer-1", reply(current.clone()));

        let older = state_with_metadata("peer-1", "Alice", 1, 1, 1, 4, 0);
        assert_eq!(
            registry.record_poll("peer-1", reply(older)),
            PollOutcome::Stale
        );
        let mut conflict = current.clone();
        conflict.clicks = 999;
        assert_eq!(
            registry.record_poll("peer-1", reply(conflict)),
            PollOutcome::Disordered
        );
        let wrong_generation = state_with_metadata("peer-1", "Alice", 100, 2, 1, 6, 10);
        assert_eq!(
            registry.record_poll("peer-1", reply(wrong_generation)),
            PollOutcome::Disordered
        );
        let wrong_epoch = state_with_metadata("peer-1", "Alice", 100, 1, 2, 6, 10);
        assert_eq!(
            registry.record_poll("peer-1", reply(wrong_epoch)),
            PollOutcome::Disordered
        );
        assert_eq!(
            registry.peer("peer-1").unwrap().state.as_ref(),
            Some(&current)
        );
        assert_eq!(registry.missed_polls("peer-1"), 0);
    }

    #[test]
    fn pseudo_only_update_is_accepted_without_consuming_a_domain_revision() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        let current = state_with_metadata("peer-1", "Alice", 100, 1, 1, 5, 10);
        registry.record_poll("peer-1", reply(current));

        let renamed = state_with_metadata("peer-1", "Alicia", 100, 1, 1, 5, 10);
        assert_eq!(
            registry.record_poll("peer-1", reply(renamed.clone())),
            PollOutcome::Accepted {
                arrived: false,
                reconnected: false,
                reset: false
            }
        );
        assert_eq!(
            registry.peer("peer-1").unwrap().state.as_ref(),
            Some(&renamed)
        );

        let mut conflict = renamed;
        conflict.clicks = 101;
        assert_eq!(
            registry.record_poll("peer-1", reply(conflict)),
            PollOutcome::Disordered
        );
    }

    #[test]
    fn reset_with_new_epoch_and_generation_is_accepted() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        registry.record_poll(
            "peer-1",
            reply(state_with_metadata("peer-1", "Alice", 100, 1, 1, 5, 10)),
        );
        let reset = state_with_metadata("peer-1", "Alice", 0, 2, 2, 6, 0);
        assert_eq!(
            registry.record_poll("peer-1", reply(reset)),
            PollOutcome::Accepted {
                arrived: false,
                reconnected: false,
                reset: true
            }
        );
        assert_eq!(snapshot(&registry, 0).rows[0].clicks, 0);

        let old = state_with_metadata("peer-1", "Alice", 100, 1, 1, 99, 10);
        assert_eq!(
            registry.record_poll("peer-1", reply(old)),
            PollOutcome::Stale
        );
        let click = state_with_metadata("peer-1", "Alice", 1, 2, 2, 7, 1);
        assert_eq!(
            registry.record_poll("peer-1", reply(click)),
            PollOutcome::Accepted {
                arrived: false,
                reconnected: false,
                reset: false
            }
        );
    }

    #[test]
    fn reconnection_uses_retired_metadata_and_rejects_old_reply() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        discover(&mut registry, &service);
        let current = state_with_metadata("peer-1", "Alice", 50, 2, 2, 4, 8);
        registry.record_poll("peer-1", reply(current.clone()));

        let packet = build_announcement(&service, 0);
        let records = parse_packet(&packet).unwrap();
        registry.apply_discovery(aggregate_records(&records), "self");
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);

        discover(&mut registry, &service);
        let old = state_with_metadata("peer-1", "Alice", 999, 1, 1, 99, 99);
        assert_eq!(
            registry.record_poll("peer-1", reply(old)),
            PollOutcome::Stale
        );
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);
        assert_eq!(
            registry.record_poll("peer-1", reply(current)),
            PollOutcome::Accepted {
                arrived: true,
                reconnected: true,
                reset: false
            }
        );
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);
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
        discover(&mut registry, &service);
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn successful_poll_resets_the_missed_counter() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-1", "Alice", 4001));
        registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        registry.record_poll("peer-1", reply(state("peer-1", "Alice", 12)));
        registry.evict_unreachable();
        assert_eq!(registry.missed_polls("peer-1"), 0);
        let rows = snapshot(&registry, 0).rows;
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
            registry.record_poll("peer-1", reply(state("peer-2", "Alice", 99)));
            registry.evict_unreachable();
        }
        assert!(registry.is_empty());
    }

    #[test]
    fn duplicate_instance_announcement_does_not_replace_the_peer() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        discover(&mut registry, &service);
        let mut duplicate = service_info(&service);
        duplicate.instance_name = format!("other.{SERVICE_TYPE}");
        duplicate.port = 9999;
        discover_info(&mut registry, duplicate);
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.duplicate_discoveries(), 1);
        assert_eq!(registry.peer("peer-1").unwrap().info.port, 4001);
    }

    #[test]
    fn redraws_only_wake_polling_when_ranking_opens() {
        let open = AtomicBool::new(false);
        for _ in 0..2 {
            for _ in 0..600 {
                assert!(!ranking_just_opened(&open, false));
            }
            assert!(ranking_just_opened(&open, true));
            for _ in 0..600 {
                assert!(!ranking_just_opened(&open, true));
            }
            assert!(!ranking_just_opened(&open, false));
            assert!(!open.load(Ordering::Acquire));
        }
    }

    #[test]
    fn polling_frequency_follows_panel_visibility() {
        assert_eq!(POLL_INTERVAL_PANEL_CLOSED, Duration::from_secs(5));
        assert_eq!(POLL_INTERVAL_PANEL_OPEN, Duration::from_secs(1));
        assert_eq!(poll_interval(false), POLL_INTERVAL_PANEL_CLOSED);
        assert_eq!(poll_interval(true), POLL_INTERVAL_PANEL_OPEN);
        assert_eq!(
            remaining_poll_interval(Duration::from_secs(2), false),
            Duration::from_secs(3)
        );
        assert_eq!(
            remaining_poll_interval(Duration::from_millis(200), true),
            Duration::from_millis(800)
        );
        assert_eq!(
            remaining_poll_interval(Duration::from_secs(6), false),
            Duration::ZERO
        );
    }

    #[test]
    fn ranking_orders_by_clicks_then_stable_id() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("peer-b", "Bob", 4001));
        discover(&mut registry, &fake_service("peer-a", "Alice", 4002));
        registry.record_poll("peer-b", reply(state("peer-b", "Bob", 500)));
        registry.record_poll("peer-a", reply(state("peer-a", "Alice", 500)));
        let rows = snapshot(&registry, 500).rows;
        let ids: Vec<&str> = rows.iter().map(|row| row.instance_id.as_str()).collect();
        assert_eq!(ids, vec!["peer-a", "peer-b", "self"]);
        assert_eq!(rows[0].rank, 1);
        assert_eq!(rows[2].rank, 3);
        assert!(rows[2].is_self);
        assert!(rows.iter().all(|row| row.clicks_per_hour == 7));
        let rows = snapshot(&registry, 900).rows;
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
    fn temporary_identity_is_valid_without_creating_a_config_file() {
        let dir = temp_dir("temporary-identity");
        let identity = temporary_identity();
        assert!(validate_identity(&identity, &identity.pseudo).is_ok());
        assert!(!config_path(&dir).exists());
        assert!(validate_identity(&identity, "").is_err());
        assert!(validate_identity(&identity, "pseudo ").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn offline_pseudo_persists_without_changing_the_instance() {
        let dir = temp_dir("offline-pseudo");
        let identity = LocalIdentity {
            instance_id: "self".to_string(),
            pseudo: "Avant".to_string(),
        };
        save_config(
            &dir,
            &LocalConfig {
                instance_id: identity.instance_id.clone(),
                pseudo: identity.pseudo.clone(),
            },
        )
        .unwrap();

        let updated = persist_offline_pseudo(&dir, &identity, "Après").unwrap();
        assert_eq!(updated.instance_id, identity.instance_id);
        assert_eq!(updated.pseudo, "Après");
        assert_eq!(load_config(&dir).unwrap().unwrap().pseudo, "Après");
        assert!(persist_offline_pseudo(&dir, &identity, " faux").is_err());
        assert_eq!(load_config(&dir).unwrap().unwrap().pseudo, "Après");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn offline_pseudo_refuses_to_overwrite_another_instances_config() {
        let dir = temp_dir("offline-pseudo-owner");
        let owner = LocalIdentity {
            instance_id: "owner".to_string(),
            pseudo: "Propriétaire".to_string(),
        };
        save_config(
            &dir,
            &LocalConfig {
                instance_id: owner.instance_id.clone(),
                pseudo: owner.pseudo.clone(),
            },
        )
        .unwrap();
        let other = LocalIdentity {
            instance_id: "other".to_string(),
            pseudo: "Autre".to_string(),
        };

        let error = persist_offline_pseudo(&dir, &other, "Remplacement").unwrap_err();
        assert_eq!(error.persistence, PseudoPersistence::Unknown);
        let preserved = load_config(&dir).unwrap().unwrap();
        assert_eq!(preserved.instance_id, "owner");
        assert_eq!(preserved.pseudo, "Propriétaire");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pseudo_update_persists_and_updates_next_announcement() {
        let dir = temp_dir("pseudo-update");
        let config = LocalConfig {
            instance_id: "self".to_string(),
            pseudo: "Avant".to_string(),
        };
        save_config(&dir, &config).unwrap();
        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: config.instance_id.clone(),
            pseudo: config.pseudo.clone(),
        }));
        let service = Arc::new(Mutex::new(local_service(
            &config,
            Ipv4Addr::LOCALHOST,
            4001,
        )));

        persist_pseudo(&dir, &identity, &service, "Après").unwrap();
        // Une nouvelle tentative avec le même pseudo ne court-circuite plus la
        // vérification du fichier et la future annonce.
        persist_pseudo(&dir, &identity, &service, "Après").unwrap();
        assert_eq!(load_config(&dir).unwrap().unwrap().pseudo, "Après");
        assert_eq!(lock_unpoison(&identity).pseudo, "Après");
        let announcement = lock_unpoison(&service).clone();
        let records = parse_packet(&build_announcement(&announcement, ANNOUNCE_TTL)).unwrap();
        let update = aggregate_records(&records);
        assert_eq!(update.discovered[0].pseudo, "Après");
        assert_eq!(update.discovered[0].protocol_version, 2);

        assert!(persist_pseudo(&dir, &identity, &service, " invalide ").is_err());
        assert_eq!(load_config(&dir).unwrap().unwrap().pseudo, "Après");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pseudo_failure_classification_uses_the_file_readback() {
        let dir = temp_dir("pseudo-failure-classification");
        let identity = LocalIdentity {
            instance_id: "self".to_string(),
            pseudo: "Avant".to_string(),
        };
        save_config(
            &dir,
            &LocalConfig {
                instance_id: identity.instance_id.clone(),
                pseudo: "Après".to_string(),
            },
        )
        .unwrap();

        let persisted = classify_pseudo_failure(
            &dir,
            &identity,
            "Après",
            NetError::InvalidConfig("écriture simulée".to_string()),
        );
        assert_eq!(persisted.persistence, PseudoPersistence::Persisted);
        assert_eq!(persisted.identity.pseudo, "Après");

        let not_persisted = classify_pseudo_failure(
            &dir,
            &identity,
            "Autre",
            NetError::InvalidConfig("écriture simulée".to_string()),
        );
        assert_eq!(not_persisted.persistence, PseudoPersistence::NotPersisted);
        assert_eq!(not_persisted.identity.pseudo, "Après");

        std::fs::write(dir.join(CONFIG_FILE_NAME), b"{ illisible").unwrap();
        let unknown = classify_pseudo_failure(
            &dir,
            &identity,
            "Après",
            NetError::InvalidConfig("écriture simulée".to_string()),
        );
        assert_eq!(unknown.persistence, PseudoPersistence::Unknown);
        assert_eq!(unknown.identity, identity);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn config_replace_leaves_no_temporary_file() {
        let dir = temp_dir("config-replace");
        let mut config = LocalConfig {
            instance_id: "self".to_string(),
            pseudo: "Avant".to_string(),
        };
        save_config(&dir, &config).unwrap();
        config.pseudo = "Après".to_string();
        save_config(&dir, &config).unwrap();
        assert_eq!(load_config(&dir).unwrap(), Some(config));
        let temporary_leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(temporary_leftovers, 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn local_state_comes_from_domain_without_exposing_real_clicks() {
        let mut domain = DomainState::new(7);
        domain.click(RateTime::new(1, 1)).unwrap();
        domain.click(RateTime::new(1, 1)).unwrap();
        let local = LocalState::from_domain(&domain).unwrap();
        let identity = LocalIdentity {
            instance_id: "self".to_string(),
            pseudo: "Moi".to_string(),
        };
        let response = StateResponse::from_local(&identity, &local).unwrap();
        assert_eq!(response.clicks, 2);
        assert_eq!(response.epoch, epoch(7));
        let value = serde_json::to_value(response).unwrap();
        assert!(value.get("real").is_none());
        assert!(value.get("counters").is_none());
        assert_eq!(value.get("clicks").unwrap(), 2);
    }

    #[test]
    fn http_state_server_answers_the_polling_client() {
        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: "self".to_string(),
            pseudo: "Moi".to_string(),
        }));
        let local = Arc::new(Mutex::new(LocalState::new(1, epoch(1), 1, 42, 7)));
        let server = StateServer::spawn(
            Arc::clone(&identity),
            Arc::clone(&local),
            Arc::new(RuntimeHealth::new()),
        )
        .unwrap();
        let response = compatible(
            fetch_state(Ipv4Addr::LOCALHOST, server.port(), Duration::from_secs(2)).unwrap(),
        );
        assert_eq!(response.clicks, 42);
        assert_eq!(response.clicks_per_hour, 7);
        assert_eq!(response.pseudo, "Moi");
        assert_eq!(response.instance_id, "self");
        assert_eq!(response.protocol_version, PROTOCOL_VERSION);
    }

    #[test]
    fn qualification_http_reconnect_after_reset_rejects_delayed_score() {
        let mut registry = PeerRegistry::new();
        let server = test_server("peer-1", "Alice", 900);
        let id = "peer-1";
        discover(&mut registry, &fake_service(id, "Alice", server.port()));
        let read = |port| fetch_state(Ipv4Addr::LOCALHOST, port, Duration::from_secs(2));
        let delayed = compatible(read(server.port()).unwrap());
        registry.record_poll(id, reply(delayed.clone()));
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);
        drop(server);
        for _ in 0..MAX_MISSED_POLLS {
            registry.record_poll(id, Err(NetError::InvalidHttp("offline".into())));
            registry.evict_unreachable();
        }
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);

        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: id.into(),
            pseudo: "Alice".into(),
        }));
        let local = Arc::new(Mutex::new(LocalState::new(2, epoch(2), 1, 0, 0)));
        let health = Arc::new(RuntimeHealth::new());
        let server = StateServer::spawn(identity, Arc::clone(&local), health).unwrap();
        discover(&mut registry, &fake_service(id, "Alice", server.port()));
        // Un reset réel incrémente aussi la révision. Refuser une époque
        // nouvelle avec une révision inchangée avant de recevoir le reset.
        let invalid = registry.record_poll(id, read(server.port()));
        assert_eq!(invalid, PollOutcome::Disordered);
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);
        for total in 0..12 {
            let revision = delayed.revision + 1 + total;
            *local.lock().unwrap() = LocalState::new(2, epoch(2), revision, total, 0);
            let fresh = read(server.port()).unwrap();
            assert!(matches!(
                registry.record_poll(id, Ok(fresh)),
                PollOutcome::Accepted { .. }
            ));
            let outcome = registry.record_poll(id, reply(delayed.clone()));
            assert_eq!(outcome, PollOutcome::Stale);
            let view = snapshot(&registry, 0);
            assert_eq!(view.rows.len(), 2);
            assert_eq!(view.rows[0].clicks, total);
        }
    }

    fn test_server(instance_id: &str, pseudo: &str, total: u64) -> StateServer {
        let identity = Arc::new(Mutex::new(LocalIdentity {
            instance_id: instance_id.to_string(),
            pseudo: pseudo.to_string(),
        }));
        let local = Arc::new(Mutex::new(LocalState::new(1, epoch(1), 1, total, 7)));
        StateServer::spawn(identity, local, Arc::new(RuntimeHealth::new())).unwrap()
    }

    fn raw_http(port: u16, request: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.write_all(request).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        response
    }

    fn serve_once(response: &'static [u8]) -> (u16, JoinHandle<()>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1_024];
            let _ = stream.read(&mut request);
            stream.write_all(response).unwrap();
        });
        (port, handle)
    }

    #[test]
    fn discovery_cache_reassembles_split_packets_and_expires() {
        let service = fake_service("peer-1", "Alice", 4001);
        let records = parse_packet(&build_announcement(&service, ANNOUNCE_TTL)).unwrap();
        let started = Instant::now();
        let mut cache = DiscoveryCache::default();

        for record in &records {
            cache.apply_records(std::slice::from_ref(record), started);
        }
        let update = cache.apply_records(&[], started);
        assert_eq!(update.discovered.len(), 1);
        assert_eq!(update.discovered[0].instance_id, "peer-1");

        let expired = cache.apply_records(
            &[],
            started + Duration::from_secs(u64::from(ANNOUNCE_TTL) + 1),
        );
        assert!(expired.discovered.is_empty());
        assert!(expired.removed.contains(&service.instance_name));
    }

    #[test]
    fn discovery_cache_applies_goodbye() {
        let service = fake_service("peer-1", "Alice", 4001);
        let started = Instant::now();
        let mut cache = DiscoveryCache::default();
        let records = parse_packet(&build_announcement(&service, ANNOUNCE_TTL)).unwrap();
        cache.apply_records(&records, started);

        let goodbye = parse_packet(&build_announcement(&service, 0)).unwrap();
        let update = cache.apply_records(&goodbye, started);
        assert!(update.discovered.is_empty());
        assert!(update.removed.contains(&service.instance_name));
    }

    #[test]
    fn discovery_cache_partial_goodbye_does_not_reappear_from_stale_records() {
        let service = fake_service("peer-1", "Alice", 4001);
        let started = Instant::now();
        let mut cache = DiscoveryCache::default();
        let records = parse_packet(&build_announcement(&service, ANNOUNCE_TTL)).unwrap();
        cache.apply_records(&records, started);

        let goodbye = parse_packet(&build_announcement(&service, 0)).unwrap();
        let ptr_goodbye = goodbye
            .iter()
            .find(|record| matches!(record, Record::Ptr { .. }))
            .unwrap();
        let update = cache.apply_records(std::slice::from_ref(ptr_goodbye), started);
        assert!(update.discovered.is_empty());
        assert!(update.removed.contains(&service.instance_name));

        let stale: Vec<Record> = records
            .iter()
            .filter_map(|record| match record {
                Record::Ptr { .. } => None,
                _ => Some(record.clone()),
            })
            .collect();
        let update = cache.apply_records(&stale, started + Duration::from_secs(1));
        assert!(update.discovered.is_empty());
        assert!(cache
            .apply_records(&[], started + Duration::from_secs(2))
            .discovered
            .is_empty());
    }

    #[test]
    fn periodic_discovery_does_not_reset_missed_polls() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        discover(&mut registry, &service);

        registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        discover(&mut registry, &service);
        registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        registry.evict_unreachable();
        registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        registry.evict_unreachable();
        assert!(registry.is_empty());
    }

    #[test]
    fn http_server_rejects_invalid_routes_methods_and_headers() {
        let server = test_server("self", "Moi", 42);

        let response = raw_http(
            server.port(),
            b"GET /state-extra HTTP/1.0\r\nHost: localhost\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&response).starts_with("HTTP/1.0 404"));

        let response = raw_http(
            server.port(),
            b"POST /state HTTP/1.0\r\nHost: localhost\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&response).starts_with("HTTP/1.0 405"));

        let response = raw_http(server.port(), b"GET /state HTTP/1.0\r\nBroken\r\n\r\n");
        assert!(String::from_utf8_lossy(&response).starts_with("HTTP/1.0 400"));
    }

    #[test]
    fn http_client_rejects_bad_status_and_content_length() {
        let (port, handle) =
            serve_once(b"HTTP/1.0 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n");
        assert!(fetch_state(Ipv4Addr::LOCALHOST, port, Duration::from_secs(2)).is_err());
        handle.join().unwrap();

        let (port, handle) = serve_once(
            b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: 999\r\n\r\n{}",
        );
        assert!(fetch_state(Ipv4Addr::LOCALHOST, port, Duration::from_secs(2)).is_err());
        handle.join().unwrap();
    }

    #[test]
    fn config_rejects_invalid_identity_and_unknown_fields() {
        let dir = temp_dir("invalid-config");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(config_path(&dir), r#"{"instance_id":"self","pseudo":""}"#).unwrap();
        assert!(matches!(load_config(&dir), Err(NetError::InvalidConfig(_))));

        std::fs::write(
            config_path(&dir),
            r#"{"instance_id":"self","pseudo":"Moi","admin":true}"#,
        )
        .unwrap();
        assert!(matches!(load_config(&dir), Err(NetError::InvalidJson(_))));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn manual_peer_address_requires_unicast_ipv4_and_a_nonzero_port() {
        assert_eq!(
            parse_manual_peer(" 192.168.1.20:43127 ").unwrap(),
            (Ipv4Addr::new(192, 168, 1, 20), 43_127)
        );
        assert_eq!(
            parse_manual_peer("127.0.0.1:4001").unwrap(),
            (Ipv4Addr::LOCALHOST, 4_001)
        );
        for invalid in [
            "localhost:4001",
            "192.168.1.20",
            "192.168.1.20:0",
            "0.0.0.0:4001",
            "224.0.0.251:5353",
            "255.255.255.255:4001",
            "[::1]:4001",
        ] {
            assert!(
                parse_manual_peer(invalid).is_err(),
                "valeur acceptée : {invalid}"
            );
        }
    }

    #[test]
    fn manual_peer_survives_goodbye_and_eviction_but_hidden_while_unreachable() {
        let mut registry = PeerRegistry::new();
        let service = fake_service("peer-1", "Alice", 4001);
        let info = service_info(&service);
        let instance_name = info.instance_name.clone();
        registry.insert_manual(info);
        let current = state("peer-1", "Alice", 12);
        registry.record_poll("peer-1", reply(current.clone()));
        assert_eq!(registry.manual_len(), 1);
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);

        registry.apply_discovery(
            DiscoveryUpdate {
                discovered: Vec::new(),
                removed: vec![instance_name],
            },
            "self",
        );
        assert_eq!(registry.len(), 1);
        for _ in 0..MAX_MISSED_POLLS {
            registry.record_poll("peer-1", Err(NetError::InvalidHttp("test".to_string())));
        }
        registry.evict_unreachable();
        assert_eq!(registry.len(), 1);
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);
        assert_eq!(registry.polling_targets().len(), 1);

        registry.record_poll("peer-1", reply(current));
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);
    }

    #[test]
    fn refused_manual_state_restores_the_previous_validated_peer() {
        let mut registry = PeerRegistry::new();
        let info = service_info(&fake_service("peer-1", "Alice", 4001));
        let current = state_with_metadata("peer-1", "Alice", 100, 1, 1, 5, 10);
        registry.insert_manual(info.clone());
        registry.record_poll("peer-1", reply(current.clone()));

        let mut conflict = current.clone();
        conflict.clicks = 101;
        assert_eq!(
            registry.apply_manual_state(info, conflict),
            PollOutcome::Disordered
        );
        let peer = registry.peer("peer-1").unwrap();
        assert_eq!(peer.status, PeerStatus::Compatible);
        assert_eq!(peer.state.as_ref(), Some(&current));
        assert!(peer.manual);
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);
    }

    #[test]
    fn mismatched_manual_state_leaves_no_ghost_peer() {
        let mut registry = PeerRegistry::new();
        let info = service_info(&fake_service("peer-1", "Alice", 4001));
        let other = state("peer-2", "Bob", 12);
        assert_eq!(
            registry.apply_manual_state(info, other),
            PollOutcome::Failed
        );
        assert!(registry.is_empty());
    }

    #[test]
    fn manual_peer_is_retried_even_after_an_incompatible_reply() {
        let mut registry = PeerRegistry::new();
        registry.insert_manual(service_info(&fake_service("peer-1", "Alice", 4001)));
        registry.record_poll(
            "peer-1",
            Ok(StateReply::Incompatible {
                protocol_version: 9,
            }),
        );
        assert_eq!(registry.polling_targets().len(), 1);
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);
    }

    #[test]
    fn stale_manual_reply_restores_a_previously_validated_peer() {
        let mut registry = PeerRegistry::new();
        let info = service_info(&fake_service("peer-1", "Alice", 4001));
        let current = state_with_metadata("peer-1", "Alice", 100, 1, 1, 5, 10);
        registry.insert_manual(info.clone());
        registry.record_poll("peer-1", reply(current.clone()));
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);

        // Une nouvelle validation manuelle conserve l'ancien état mais remet
        // temporairement le pair en attente de sa réponse HTTP.
        registry.insert_manual(info);
        assert_eq!(snapshot(&registry, 0).rows.len(), 1);
        let older = state_with_metadata("peer-1", "Alice", 1, 1, 1, 4, 0);
        assert_eq!(
            registry.record_poll("peer-1", reply(older)),
            PollOutcome::Stale
        );
        assert_eq!(snapshot(&registry, 0).rows.len(), 2);
        assert_eq!(
            registry.peer("peer-1").unwrap().state.as_ref(),
            Some(&current)
        );
    }

    #[test]
    fn manual_only_snapshot_excludes_automatic_peers() {
        let mut registry = PeerRegistry::new();
        let automatic = fake_service("automatic", "Auto", 4001);
        discover(&mut registry, &automatic);
        registry.record_poll("automatic", reply(state("automatic", "Auto", 20)));

        let manual = service_info(&fake_service("manual", "Manuel", 4002));
        registry.insert_manual(manual);
        registry.record_poll("manual", reply(state("manual", "Manuel", 10)));
        assert_eq!(snapshot(&registry, 0).rows.len(), 3);

        let degraded = registry.manual_snapshot(&state("self", "Moi", 0)).unwrap();
        assert_eq!(degraded.rows.len(), 2);
        assert!(degraded.rows.iter().any(|row| row.instance_id == "manual"));
        assert!(degraded
            .rows
            .iter()
            .all(|row| row.instance_id != "automatic"));
    }

    #[test]
    fn probe_requires_direct_v2_response_from_another_machine() {
        let mut info = service_info(&fake_service("peer", "Alice", 4001));
        let source = info.addr;
        let local = Ipv4Addr::new(192, 168, 1, 3);
        assert!(interfaces::responds(&info, source, &[local], "me"));
        assert!(!interfaces::responds(&info, local, &[local], "me"));
        assert!(!interfaces::responds(&info, source, &[source], "me"));
        assert!(!interfaces::responds(&info, source, &[local], "peer"));
        info.protocol_version += 1;
        assert!(!interfaces::responds(&info, source, &[local], "me"));
    }

    #[test]
    fn switching_lan_retires_automatic_peers_and_preserves_manual_entries() {
        let mut registry = PeerRegistry::new();
        discover(&mut registry, &fake_service("auto", "Alice", 4001));
        registry.record_poll("auto", reply(state("auto", "Alice", 20)));
        registry.insert_manual(service_info(&fake_service("manual", "Bob", 4002)));
        assert!(registry.last_sync.is_some());
        registry.reset_discovery();
        assert_eq!(registry.manual_len(), 1);
        assert!(registry.retired.contains_key("auto"));
        assert!(!registry.peers.contains_key("auto"));
        assert!(registry.last_sync.is_none());
    }

    #[test]
    fn poll_targets_fetches_multiple_peers() {
        let first = test_server("peer-1", "Alice", 10);
        let second = test_server("peer-2", "Bob", 20);
        let results = poll_targets(vec![
            PollingTarget {
                instance_id: "peer-1".to_string(),
                addr: Ipv4Addr::LOCALHOST,
                port: first.port(),
            },
            PollingTarget {
                instance_id: "peer-2".to_string(),
                addr: Ipv4Addr::LOCALHOST,
                port: second.port(),
            },
        ]);

        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|(_, result)| result.is_ok()));
    }
}

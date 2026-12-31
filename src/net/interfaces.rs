use super::*;

pub(super) fn responds(
    info: &ServiceInfo,
    source: Ipv4Addr,
    items: &[Ipv4Addr],
    self_id: &str,
) -> bool {
    info.protocol_version == PROTOCOL_VERSION
        && info.instance_id != self_id
        && info.addr == source
        && info.port != 0
        && !items.contains(&info.addr)
}

#[cfg(target_os = "linux")]
fn addresses() -> Vec<Ipv4Addr> {
    use nix::net::if_::InterfaceFlags;
    use nix::sys::socket::SockAddr;

    let Ok(items) = nix::ifaddrs::getifaddrs() else {
        return Vec::new();
    };
    items
        .filter(|item| {
            item.flags.contains(
                InterfaceFlags::IFF_UP
                    | InterfaceFlags::IFF_RUNNING
                    | InterfaceFlags::IFF_MULTICAST,
            )
        })
        .filter_map(|item| match item.address {
            Some(SockAddr::Inet(address)) => match address.to_std() {
                SocketAddr::V4(addr) => Some(*addr.ip()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn addresses() -> Vec<Ipv4Addr> {
    use std::mem::size_of;
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRTABLE};

    let mut size = 0;
    // SAFETY: première passe de dimensionnement, sans tampon de sortie.
    unsafe { GetIpAddrTable(std::ptr::null_mut(), &mut size, 0) };
    if size < size_of::<MIB_IPADDRTABLE>() as u32 || size > 1_048_576 {
        return Vec::new();
    }
    let mut words = vec![0u32; (size as usize).div_ceil(4)];
    let table = words.as_mut_ptr().cast::<MIB_IPADDRTABLE>();
    // SAFETY: table de DWORD alignée, mémoire conservée pendant la copie.
    unsafe {
        if GetIpAddrTable(table, &mut size, 0) != 0 {
            return Vec::new();
        }
        let count = (*table).dwNumEntries as usize;
        let first = (*table).table.as_ptr();
        if count > (words.len() * 4 - 4) / std::mem::size_of_val(&*first) {
            return Vec::new();
        }
        std::slice::from_raw_parts(first, count)
            .iter()
            .map(|row| Ipv4Addr::from(row.dwAddr.to_ne_bytes()))
            .collect()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn addresses() -> Vec<Ipv4Addr> {
    Vec::new()
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub(super) fn outgoing(socket: &UdpSocket, addr: Ipv4Addr) -> std::io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{setsockopt, IPPROTO_IP, IP_MULTICAST_IF};

    let bytes = addr.octets();
    // SAFETY: Winsock copie les quatre octets pendant cet appel synchrone.
    let result = unsafe {
        setsockopt(
            socket.as_raw_socket() as usize,
            IPPROTO_IP,
            IP_MULTICAST_IF,
            bytes.as_ptr(),
            4,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub(super) fn candidates() -> Vec<Ipv4Addr> {
    let route = local_ipv4();
    let mut items = addresses();
    items.push(route);
    items.retain(|ip| {
        !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast()
    });
    items.sort_by_key(|ip| (*ip != route, !ip.is_private(), *ip));
    items.dedup();
    items
}

pub(super) fn choose(
    items: &[Ipv4Addr],
    manual: Option<Ipv4Addr>,
    confirmed: Option<Ipv4Addr>,
) -> Ipv4Addr {
    manual
        .filter(|ip| items.contains(ip))
        .or_else(|| confirmed.filter(|ip| items.contains(ip)))
        .or_else(|| items.first().copied())
        .unwrap_or(Ipv4Addr::LOCALHOST)
}

// Requête DNS-SD sans pseudo ni score. Seules les réponses V2 directes comptent.
pub(super) fn probe(items: &[Ipv4Addr], self_id: &str) -> Option<Ipv4Addr> {
    let mut sockets = Vec::new();
    for &ip in items
        .iter()
        .filter(|ip| ip.is_private() || ip.is_link_local())
        .take(8)
    {
        let Ok(socket) = UdpSocket::bind((ip, 0)) else {
            continue;
        };
        #[cfg(target_os = "linux")]
        if linux_socket::configure_fallback_socket(&socket, ip).is_err() {
            continue;
        }
        #[cfg(windows)]
        if outgoing(&socket, ip).is_err() {
            continue;
        }
        if socket.set_nonblocking(true).is_ok()
            && socket
                .send_to(&build_query(true), (MDNS_GROUP, MDNS_PORT))
                .is_ok()
        {
            sockets.push((ip, socket));
        }
    }
    if sockets.is_empty() {
        return None;
    }
    let mut buf = [0u8; 9000];
    for _ in 0..6 {
        thread::sleep(Duration::from_millis(25));
        for (ip, socket) in &sockets {
            let Ok((len, SocketAddr::V4(source))) = socket.recv_from(&mut buf) else {
                continue;
            };
            let Ok(records) = parse_packet(&buf[..len]) else {
                continue;
            };
            if aggregate_records(&records)
                .discovered
                .iter()
                .any(|info| responds(info, *source.ip(), items, self_id))
            {
                return Some(*ip);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_then_peer_then_route_then_offline() {
        let a = Ipv4Addr::new(192, 168, 1, 2);
        let b = Ipv4Addr::new(10, 0, 0, 2);
        assert_eq!(choose(&[a, b], Some(a), Some(b)), a);
        assert_eq!(choose(&[a, b], None, Some(b)), b);
        assert_eq!(choose(&[a], Some(b), Some(b)), a);
        assert_eq!(choose(&[], Some(a), Some(b)), Ipv4Addr::LOCALHOST);
        assert_eq!(choose(&[b], None, None), b);
    }
}

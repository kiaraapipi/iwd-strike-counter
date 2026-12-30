//! Socket mDNS Linux avec réutilisation du port et interface explicite.
//! Tout le FFI est confiné ici ; le reste du crate conserve `unsafe_code = "deny"`.
#![allow(unsafe_code)]

use nix::libc;
use std::{
    io,
    mem::{size_of, forget},
    net::{Ipv4Addr, UdpSocket},
    os::unix::io::{AsRawFd, FromRawFd, RawFd},
};

#[derive(Debug)]
struct FdGuard(RawFd);

impl FdGuard {
    fn fd(&self) -> RawFd {
        self.0
    }
}

impl Drop for FdGuard {
    fn drop(&mut self) {
        // SAFETY: ce garde possède le descripteur et le ferme exactement une fois.
        unsafe {
            libc::close(self.0);
        }
    }
}

fn last_error(context: &str) -> io::Error {
    let error = io::Error::last_os_error();
    io::Error::new(error.kind(), format!("{context} : {error}"))
}

fn internet_address(address: Ipv4Addr) -> libc::in_addr {
    libc::in_addr {
        // La représentation mémoire de s_addr doit contenir les octets réseau.
        s_addr: u32::from_ne_bytes(address.octets()),
    }
}

fn socket_address(port: u16) -> libc::sockaddr_in {
    libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: port.to_be(),
        sin_addr: internet_address(Ipv4Addr::UNSPECIFIED),
        sin_zero: [0; 8],
    }
}

unsafe fn set_option<T>(
    fd: RawFd,
    level: libc::c_int,
    option: libc::c_int,
    value: &T,
    context: &str,
) -> io::Result<()> {
    // SAFETY: `value` est vivant pendant l'appel et sa taille est exactement
    // celle du type C attendu par chaque option utilisée ci-dessous.
    let result = unsafe {
        libc::setsockopt(
            fd,
            level,
            option,
            (value as *const T).cast(),
            size_of::<T>() as libc::socklen_t,
        )
    };
    if result == -1 {
        Err(last_error(context))
    } else {
        Ok(())
    }
}

/// Configure l'interface sortante du repli éphémère sans exiger une
/// appartenance multicast. Les réponses QU restent ainsi joignables en unicast,
/// tandis que les requêtes sortantes utilisent la même interface que le service.
pub fn configure_fallback_socket(socket: &UdpSocket, interface: Ipv4Addr) -> io::Result<()> {
    if interface.is_unspecified() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "interface IPv4 de repli invalide",
        ));
    }
    let interface_address = internet_address(interface);
    let ttl: u8 = 255;
    let loop_enabled: u8 = 1;
    // SAFETY: le socket reste vivant pendant les appels et chaque option
    // reçoit le type C attendu par Linux.
    unsafe {
        set_option(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_IF,
            &interface_address,
            "IP_MULTICAST_IF du repli impossible",
        )?;
        set_option(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_TTL,
            &ttl,
            "IP_MULTICAST_TTL du repli impossible",
        )?;
        set_option(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_LOOP,
            &loop_enabled,
            "IP_MULTICAST_LOOP du repli impossible",
        )?;
    }
    Ok(())
}

/// Lie un socket UDP mDNS partagé et le joint sur l'interface IPv4 choisie.
/// Le port reste paramétré pour permettre des tests sans toucher au port 5353.
pub fn bind_mdns_socket(
    interface: Ipv4Addr,
    group: Ipv4Addr,
    port: u16,
) -> io::Result<UdpSocket> {
    if interface.is_unspecified() || !group.is_multicast() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "interface IPv4 ou groupe multicast invalide",
        ));
    }

    // SAFETY: les constantes décrivent un socket IPv4 datagramme close-on-exec ;
    // aucun pointeur n'est fourni. Le descripteur retourné est contrôlé ci-dessous.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if fd == -1 {
        return Err(last_error("socket mDNS impossible"));
    }
    let guard = FdGuard(fd);

    let enabled: libc::c_int = 1;
    // Ne pas exiger SO_REUSEPORT : un service mDNS déjà présent peut ne pas
    // l'avoir activé. SO_REUSEADDR est tenté seul, et tout refus de bind bascule
    // explicitement vers le port éphémère dans DiscoverySocket::bind.
    // SAFETY: le descripteur et la valeur sont valides ; l'option attend un int C.
    unsafe {
        set_option(
            guard.fd(),
            libc::SOL_SOCKET,
            libc::SO_REUSEADDR,
            &enabled,
            "SO_REUSEADDR impossible",
        )?;
    }

    let address = socket_address(port);
    // SAFETY: `address` est une sockaddr_in initialisée et la longueur fournie
    // est exactement celle de cette structure.
    let bound = unsafe {
        libc::bind(
            guard.fd(),
            (&address as *const libc::sockaddr_in).cast(),
            size_of::<libc::sockaddr_in>() as libc::socklen_t,
        )
    };
    if bound == -1 {
        return Err(last_error("bind mDNS impossible"));
    }

    let interface_address = internet_address(interface);
    let ttl: u8 = 255;
    let loop_enabled: u8 = 1;
    let membership = libc::ip_mreq {
        imr_multiaddr: internet_address(group),
        imr_interface: interface_address,
    };
    // SAFETY: les structures in_addr/ip_mreq sont initialisées et leurs tailles
    // correspondent aux options IPv4 Linux utilisées.
    unsafe {
        set_option(
            guard.fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_IF,
            &interface_address,
            "IP_MULTICAST_IF impossible",
        )?;
        set_option(
            guard.fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_TTL,
            &ttl,
            "IP_MULTICAST_TTL impossible",
        )?;
        set_option(
            guard.fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_LOOP,
            &loop_enabled,
            "IP_MULTICAST_LOOP impossible",
        )?;
        set_option(
            guard.fd(),
            libc::IPPROTO_IP,
            libc::IP_ADD_MEMBERSHIP,
            &membership,
            "IP_ADD_MEMBERSHIP impossible",
        )?;
    }

    // SAFETY: le descripteur est valide, ouvert et encore possédé par `guard`.
    // Après la conversion, `forget` évite toute double fermeture.
    let socket = unsafe { UdpSocket::from_raw_fd(guard.fd()) };
    forget(guard);
    Ok(socket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_octets_keep_their_network_order() {
        let address = internet_address(Ipv4Addr::new(192, 168, 1, 20));
        assert_eq!(address.s_addr.to_ne_bytes(), [192, 168, 1, 20]);
    }

    #[test]
    fn socket_address_uses_network_byte_order() {
        let address = socket_address(5_353);
        assert_eq!(address.sin_family, libc::AF_INET as libc::sa_family_t);
        assert_eq!(u16::from_be(address.sin_port), 5_353);
        assert_eq!(address.sin_addr.s_addr.to_ne_bytes(), [0, 0, 0, 0]);
        assert_eq!(address.sin_zero, [0; 8]);
    }

    #[test]
    fn invalid_interface_or_group_is_rejected_before_any_socket_call() {
        assert!(bind_mdns_socket(
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::new(224, 0, 0, 251),
            0
        )
        .is_err());
        assert!(bind_mdns_socket(Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).is_err());
    }
}

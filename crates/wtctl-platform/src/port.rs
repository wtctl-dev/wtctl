use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};

use tokio::net::TcpSocket;

/// Whether a program uses this TCP port, on any address of the machine.
#[must_use]
pub fn is_port_in_use(port: u16) -> bool {
    // Nothing listens on these sockets, so no one can connect to them, and no
    // firewall asks about them. `SO_REUSEADDR` is not set, because macOS would
    // then allow a port that a program uses on a single address.
    let ipv4 = TcpSocket::new_v4().and_then(|s| s.bind((Ipv4Addr::UNSPECIFIED, port).into()));
    let ipv6 = TcpSocket::new_v6().and_then(|s| s.bind((Ipv6Addr::UNSPECIFIED, port).into()));
    // Any other error, such as that of a machine without IPv6, says nothing
    // about the port.
    [ipv4, ipv6].iter().any(|bound| {
        let error = bound.as_ref().err();
        error.is_some_and(|error| error.kind() == io::ErrorKind::AddrInUse)
    })
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn a_port_is_in_use_whichever_address_a_program_listens_on() {
        for address in ["127.0.0.1:0", "0.0.0.0:0", "[::1]:0", "[::]:0"] {
            let listener = TcpListener::bind(address).unwrap();
            let port = listener.local_addr().unwrap().port();
            assert!(is_port_in_use(port), "{address}");
        }
    }
}

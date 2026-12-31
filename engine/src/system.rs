//! Read-only questions to Windows: this machine's addresses and open TCP connections.
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};
use std::net::{IpAddr, UdpSocket};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetUnicastIpAddressTable, MIB_UNICASTIPADDRESS_TABLE};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC};

pub fn local_addresses() -> Vec<IpAddr> {
    let mut found = Vec::new();
    unsafe {
        let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = std::ptr::null_mut();
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut table) == 0 {
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
            for row in rows {
                let address = &row.Address;
                if address.si_family == AF_INET {
                    found.push(IpAddr::from(address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()));
                } else if address.si_family == AF_INET6 {
                    found.push(IpAddr::from(address.Ipv6.sin6_addr.u.Byte));
                }
            }
            FreeMibTable(table.cast());
        }
    }
    // if Windows would not list them, at least know the address used to go out
    if found.is_empty() {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect("192.0.2.1:9").is_ok() { found.extend(socket.local_addr().ok().map(|a| a.ip())); }
        }
    }
    found
}

/// (process id, far end) for every established TCP connection.
pub fn tcp_connections() -> Vec<(u32, (IpAddr, u16))> {
    let Ok(sockets) = get_sockets_info(AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6, ProtocolFlags::TCP) else { return Vec::new() };
    sockets.into_iter().filter_map(|socket| match socket.protocol_socket_info {
        ProtocolSocketInfo::Tcp(tcp) if tcp.state == TcpState::Established =>
            Some((*socket.associated_pids.first()?, (tcp.remote_addr.to_canonical(), tcp.remote_port))),
        _ => None,
    }).collect()
}

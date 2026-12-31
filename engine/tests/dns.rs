use guard_engine::dns;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

fn question(id: u16, name: &str) -> Vec<u8> {
    let mut m = id.to_be_bytes().to_vec();
    m.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.') { m.push(label.len() as u8); m.extend(label.as_bytes()); }
    m.extend([0, 0, 1, 0, 1]);
    m
}

#[test]
fn reads_the_name_and_refuses_rubbish() {
    assert_eq!(dns::name(&question(1, "a.Example.com")).unwrap(), "a.example.com");
    assert!(dns::name(&[1, 2, 3]).is_none());
    let mut looping = question(1, "x");
    looping.truncate(12);
    looping.extend([0xc0, 12, 0, 1, 0, 1]);
    assert!(dns::name(&looping).is_none());
}

#[test]
fn a_blocked_name_gets_no_such_name_and_others_are_forwarded() {
    // a stand-in upstream that answers by echoing the question with the reply bit set
    let upstream = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = upstream.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 512];
        while let Ok((length, from)) = upstream.recv_from(&mut buffer) {
            buffer[2] |= 0x80;
            let _ = upstream.send_to(&buffer[..length], from);
        }
    });
    let server = dns::Server::start("127.0.0.1:0".parse().unwrap(), Arc::new(|name: &str| name == "bad.example"), vec![address]).unwrap();
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    client.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let ask = |id, name: &str| {
        client.send_to(&question(id, name), server.address).unwrap();
        let mut buffer = [0u8; 512];
        let length = client.recv(&mut buffer).unwrap();
        buffer[..length].to_vec()
    };
    let refused = ask(7, "bad.example");
    assert_eq!(&refused[..2], &[0, 7]);
    assert_eq!(refused[3] & 0x0f, 3, "no such name");
    let allowed = ask(8, "good.example");
    assert_eq!(allowed[3] & 0x0f, 0);
    assert_eq!(dns::name(&allowed).unwrap(), "good.example");
}

#[test]
fn a_port_in_use_is_reported() {
    let taken = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    assert!(dns::Server::start(taken.local_addr().unwrap(), Arc::new(|_: &str| false), vec![]).is_err());
}

#[test]
fn stopping_frees_the_port() {
    let server = dns::Server::start("127.0.0.1:0".parse().unwrap(), Arc::new(|_: &str| false), vec![]).unwrap();
    let address = server.address;
    drop(server);
    assert!(UdpSocket::bind(address).is_ok());
}

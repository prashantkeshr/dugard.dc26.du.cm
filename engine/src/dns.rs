//! A small forwarding resolver: refuses listed names and passes everything else on.
use crate::store::Result;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(2);
const MAX_WAITING: usize = 256;

/// Told the looked-up name; true means refuse it.
pub type Refuse = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Where the question ends, and the name it asks about.
fn question(message: &[u8]) -> Option<(usize, String)> {
    if message.len() < 17 || message[4..6] != [0, 1] { return None; }
    let (mut at, mut name) = (12, String::new());
    loop {
        let length = *message.get(at)? as usize;
        at += 1;
        if length == 0 { break; }
        // questions are never compressed
        if length > 63 || name.len() + length > 253 { return None; }
        if !name.is_empty() { name.push('.'); }
        name.extend(message.get(at..at + length)?.iter().map(|&b| b.to_ascii_lowercase() as char));
        at += length;
    }
    (message.len() >= at + 4).then_some((at + 4, name))
}

pub fn name(message: &[u8]) -> Option<String> { question(message).map(|q| q.1) }

/// An answer carrying only the question and a result code.
fn answer(message: &[u8], end: usize, code: u8) -> Vec<u8> {
    let mut reply = message[..end].to_vec();
    reply[2] = 0x80 | (message[2] & 0x79);
    reply[3] = 0x80 | code;
    reply[6..12].fill(0);
    reply
}

struct Shared { refuse: Refuse, upstreams: RwLock<Vec<SocketAddr>>, stop: AtomicBool, waiting: AtomicUsize }

fn answers(query: &[u8], reply: &[u8]) -> bool { reply.len() >= 12 && reply[..2] == query[..2] && reply[2] & 0x80 != 0 }

fn over_udp(upstream: SocketAddr, query: &[u8]) -> Option<Vec<u8>> {
    let socket = UdpSocket::bind(if upstream.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).ok()?;
    socket.connect(upstream).ok()?;
    socket.set_read_timeout(Some(WAIT)).ok()?;
    socket.send(query).ok()?;
    let mut buffer = vec![0u8; 4096];
    let length = socket.recv(&mut buffer).ok()?;
    buffer.truncate(length);
    answers(query, &buffer).then_some(buffer)
}

fn read_message(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut length = [0u8; 2];
    stream.read_exact(&mut length).ok()?;
    let mut message = vec![0u8; u16::from_be_bytes(length) as usize];
    stream.read_exact(&mut message).ok()?;
    Some(message)
}

fn write_message(stream: &mut TcpStream, message: &[u8]) -> Option<()> {
    let mut framed = (message.len() as u16).to_be_bytes().to_vec();
    framed.extend_from_slice(message);
    stream.write_all(&framed).ok()
}

fn over_tcp(upstream: SocketAddr, query: &[u8]) -> Option<Vec<u8>> {
    let mut stream = TcpStream::connect_timeout(&upstream, WAIT).ok()?;
    stream.set_read_timeout(Some(WAIT)).ok()?;
    write_message(&mut stream, query)?;
    read_message(&mut stream).filter(|reply| answers(query, reply))
}

impl Shared {
    fn reply(&self, query: &[u8], via: fn(SocketAddr, &[u8]) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
        let (end, name) = question(query)?;
        if (self.refuse)(&name) { return Some(answer(query, end, 3)); }
        let upstreams = self.upstreams.read().unwrap().clone();
        // when no server answers, say so rather than leave the program waiting
        Some(upstreams.into_iter().find_map(|u| via(u, query)).unwrap_or_else(|| answer(query, end, 2)))
    }

    /// Runs `work` on its own thread unless too many are already waiting.
    fn spawn(self: &Arc<Self>, work: impl FnOnce(&Shared) + Send + 'static) {
        if self.waiting.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let shared = self.clone();
        let started = std::thread::Builder::new().spawn(move || { work(&shared); shared.waiting.fetch_sub(1, Ordering::SeqCst); });
        if started.is_err() { self.waiting.fetch_sub(1, Ordering::SeqCst); }
    }
}

pub struct Server { pub address: SocketAddr, shared: Arc<Shared>, threads: Vec<JoinHandle<()>> }

impl Server {
    /// Listens on UDP and TCP until dropped.
    pub fn start(address: SocketAddr, refuse: Refuse, upstreams: Vec<SocketAddr>) -> Result<Server> {
        let taken = |e: std::io::Error| format!("Cannot listen for address lookups on {address}: {e}");
        let udp = Arc::new(UdpSocket::bind(address).map_err(taken)?);
        let address = udp.local_addr().map_err(taken)?;
        let tcp = TcpListener::bind(address).map_err(taken)?;
        let shared = Arc::new(Shared { refuse, upstreams: RwLock::new(upstreams), stop: AtomicBool::new(false), waiting: AtomicUsize::new(0) });

        let (state, socket) = (shared.clone(), udp);
        let by_udp = std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                let received = socket.recv_from(&mut buffer);
                if state.stop.load(Ordering::SeqCst) { return; }
                // Windows reports a closed client port as an error here; carry on
                let Ok((length, from)) = received else { continue };
                let (query, socket) = (buffer[..length].to_vec(), socket.clone());
                state.spawn(move |shared| {
                    if let Some(reply) = shared.reply(&query, over_udp) { let _ = socket.send_to(&reply, from); }
                });
            }
        });
        let state = shared.clone();
        let by_tcp = std::thread::spawn(move || {
            for stream in tcp.incoming() {
                if state.stop.load(Ordering::SeqCst) { return; }
                let Ok(mut stream) = stream else { continue };
                state.spawn(move |shared| {
                    let _ = stream.set_read_timeout(Some(WAIT));
                    let _ = stream.set_write_timeout(Some(WAIT));
                    let Some(query) = read_message(&mut stream) else { return };
                    if let Some(reply) = shared.reply(&query, over_tcp) { let _ = write_message(&mut stream, &reply); }
                });
            }
        });
        Ok(Server { address, shared, threads: vec![by_udp, by_tcp] })
    }

    pub fn set_upstreams(&self, upstreams: Vec<SocketAddr>) { *self.shared.upstreams.write().unwrap() = upstreams; }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // wake both listeners so they notice and close their sockets
        if let Ok(socket) = UdpSocket::bind((self.address.ip(), 0)) { let _ = socket.send_to(&[0], self.address); }
        let _ = TcpStream::connect_timeout(&self.address, WAIT);
        for thread in self.threads.drain(..) { let _ = thread.join(); }
    }
}

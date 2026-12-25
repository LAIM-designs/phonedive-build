//! Answers the "Loopback" WireGuard tunnel on 127.0.0.1:51820 and hands every
//! packet for 10.7.0.1 back to this iPhone with its addresses swapped.
//!
//! The keys are the public, shared ones of the community loopback tunnel. They
//! protect nothing: the tunnel never leaves the phone and carries only 10.7.0.1.

use base64::{engine::general_purpose::STANDARD, Engine};
use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519::{PublicKey, StaticSecret};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const SERVER_PRIVATE: &str = include_str!("../keys/server_private");
pub const CLIENT_PUBLIC: &str = include_str!("../keys/client_public");
const PEER: [u8; 4] = [10, 7, 0, 1];
const BUF: usize = 65_535;

/// 0 stopped, 1 answering, 2 another app holds the port.
static STATE: AtomicI32 = AtomicI32::new(0);
static RUNNING: Mutex<Option<(Arc<AtomicBool>, JoinHandle<()>)>> = Mutex::new(None);

pub fn key(text: &str) -> [u8; 32] {
    let bytes = STANDARD.decode(text.trim()).expect("key is base64");
    bytes.try_into().expect("key has 32 bytes")
}

/// Swaps source and destination. The checksums stay right, since they only add.
fn reflect(packet: &mut [u8]) -> bool {
    if packet.len() < 20 || packet[0] >> 4 != 4 || packet[16..20] != PEER {
        return false;
    }
    let (source, destination) = packet[12..20].split_at_mut(4);
    source.swap_with_slice(destination);
    true
}

pub fn serve(port: u16, stop: &AtomicBool, state: &AtomicI32) {
    while !stop.load(Ordering::Relaxed) {
        match UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)) {
            Ok(socket) => {
                state.store(1, Ordering::Relaxed);
                answer(&socket, stop);
            }
            Err(error) => {
                state.store(if error.kind() == ErrorKind::AddrInUse { 2 } else { 0 }, Ordering::Relaxed);
            }
        }
        if !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    state.store(0, Ordering::Relaxed);
}

/// Returns when asked to stop, or when iOS has taken the socket away.
fn answer(socket: &UdpSocket, stop: &AtomicBool) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
    let mut tunnel = Tunn::new(
        StaticSecret::from(key(SERVER_PRIVATE)),
        PublicKey::from(key(CLIENT_PUBLIC)),
        None, None, 0, None,
    );
    let (mut inbox, mut plain, mut sealed) = (vec![0; BUF], vec![0; BUF], vec![0; BUF]);
    let mut client: Option<SocketAddr> = None;
    let mut greeted: Option<Instant> = None;
    let mut ticked = Instant::now();
    let mut failures = 0;

    while !stop.load(Ordering::Relaxed) {
        if ticked.elapsed() >= Duration::from_millis(250) {
            ticked = Instant::now();
            if let (TunnResult::WriteToNetwork(out), Some(to)) = (tunnel.update_timers(&mut sealed), client) {
                let _ = socket.send_to(out, to);
            }
        }
        let (size, from) = match socket.recv_from(&mut inbox) {
            Ok(got) => { failures = 0; got }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => continue,
            Err(_) => {
                failures += 1;
                if failures > 20 { return; }
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        client = Some(from);
        let mut input: &[u8] = &inbox[..size];
        loop {
            match tunnel.decapsulate(Some(from.ip()), input, &mut plain) {
                TunnResult::WriteToNetwork(out) => {
                    let _ = socket.send_to(out, from);
                    // An empty input asks for whatever is still queued.
                    input = &[];
                    continue;
                }
                TunnResult::WriteToTunnelV4(packet, _) => {
                    if reflect(packet) {
                        if let TunnResult::WriteToNetwork(out) = tunnel.encapsulate(packet, &mut sealed) {
                            let _ = socket.send_to(out, from);
                        }
                    }
                }
                // WireGuard may still use a session it made with SideInstaller or SideStore, and
                // would only notice after 15 s. Greeting it makes a new session at once.
                TunnResult::Err(_) if size >= 32 && inbox[0] == 4
                    && greeted.map_or(true, |t| t.elapsed() > Duration::from_secs(1)) => {
                    greeted = Some(Instant::now());
                    if let TunnResult::WriteToNetwork(out) = tunnel.format_handshake_initiation(&mut sealed, true) {
                        let _ = socket.send_to(out, from);
                    }
                }
                _ => {}
            }
            break;
        }
    }
}

/// Starts answering, unless it already does. Returns at once.
#[no_mangle]
pub extern "C" fn pd_loopback_start() {
    let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if running.as_ref().is_some_and(|(_, thread)| !thread.is_finished()) { return; }
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    if let Ok(thread) = std::thread::Builder::new().name("loopback".into()).spawn(move || serve(51820, &flag, &STATE)) {
        *running = Some((stop, thread));
    }
}

/// Stops and frees the port, so SideInstaller or SideStore can answer the tunnel.
#[no_mangle]
pub extern "C" fn pd_loopback_stop() {
    let taken = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((stop, thread)) = taken {
        stop.store(true, Ordering::Relaxed);
        let _ = thread.join();
    }
}

#[no_mangle]
pub extern "C" fn pd_loopback_state() -> i32 { STATE.load(Ordering::Relaxed) }

#[cfg(test)]
mod tests {
    use super::*;
    const CLIENT_PRIVATE: &str = "AIIeeUDvk3NeAFJ9BWCQvPJize/9WZibMnGJ/0rt5k4=";

    struct Server(Arc<AtomicBool>, Option<JoinHandle<()>>);
    impl Server {
        fn start(port: u16) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            let thread = std::thread::spawn(move || serve(port, &flag, &AtomicI32::new(0)));
            std::thread::sleep(Duration::from_millis(100));
            Server(stop, Some(thread))
        }
        fn stop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
            if let Some(t) = self.1.take() { t.join().unwrap(); }
        }
    }
    impl Drop for Server { fn drop(&mut self) { self.stop(); } }

    fn free_port() -> u16 { UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }
    fn client() -> Tunn {
        let secret = StaticSecret::from(key(CLIENT_PRIVATE));
        assert_eq!(PublicKey::from(&secret).as_bytes(), &key(CLIENT_PUBLIC));
        Tunn::new(secret, PublicKey::from(&StaticSecret::from(key(SERVER_PRIVATE))), None, None, 7, None)
    }
    fn packet(len: usize, to: [u8; 4], mark: u8) -> Vec<u8> {
        let mut p = vec![mark; len];
        p[0] = 0x45;
        p[2..4].copy_from_slice(&(len as u16).to_be_bytes());
        p[12..16].copy_from_slice(&[10, 7, 0, 10]);
        p[16..20].copy_from_slice(&to);
        p
    }
    /// Sends one packet and waits for it to come back. Keeps pumping handshakes.
    fn trip(tunnel: &mut Tunn, socket: &UdpSocket, port: u16, sent: &[u8], wait: Duration) -> Option<Vec<u8>> {
        let to = ("127.0.0.1", port);
        let (mut a, mut b) = (vec![0; BUF], vec![0; BUF]);
        socket.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        if let TunnResult::WriteToNetwork(o) = tunnel.encapsulate(sent, &mut b) { socket.send_to(o, to).unwrap(); }
        let began = Instant::now();
        while began.elapsed() < wait {
            let Ok((n, _)) = socket.recv_from(&mut a) else { continue };
            let mut input: &[u8] = &a[..n];
            loop {
                match tunnel.decapsulate(None, input, &mut b) {
                    TunnResult::WriteToNetwork(o) => { socket.send_to(o, to).unwrap(); input = &[]; continue; }
                    TunnResult::WriteToTunnelV4(p, _) => return Some(p.to_vec()),
                    _ => break,
                }
            }
        }
        None
    }

    #[test]
    fn packets_come_back_swapped() {
        let port = free_port();
        let _server = Server::start(port);
        let (mut tunnel, socket) = (client(), UdpSocket::bind("127.0.0.1:0").unwrap());
        for (i, len) in [40usize, 576, 1280, 1420].into_iter().cycle().take(400).enumerate() {
            let sent = packet(len, PEER, i as u8);
            let back = trip(&mut tunnel, &socket, port, &sent, Duration::from_secs(2)).expect("came back");
            assert_eq!(back[12..16], PEER);
            assert_eq!(back[16..20], [10, 7, 0, 10]);
            assert_eq!(back[20..], sent[20..]);
        }
    }

    #[test]
    fn other_addresses_are_dropped() {
        let port = free_port();
        let _server = Server::start(port);
        let (mut tunnel, socket) = (client(), UdpSocket::bind("127.0.0.1:0").unwrap());
        assert!(trip(&mut tunnel, &socket, port, &packet(60, PEER, 1), Duration::from_secs(2)).is_some());
        assert!(trip(&mut tunnel, &socket, port, &packet(60, [8, 8, 8, 8], 1), Duration::from_millis(400)).is_none());
    }

    /// SideInstaller answered before; PhoneDive takes over the same tunnel.
    #[test]
    fn takes_over_a_live_session_quickly() {
        let port = free_port();
        let mut first = Server::start(port);
        let (mut tunnel, socket) = (client(), UdpSocket::bind("127.0.0.1:0").unwrap());
        assert!(trip(&mut tunnel, &socket, port, &packet(60, PEER, 1), Duration::from_secs(2)).is_some());
        first.stop();
        let _second = Server::start(port);
        let began = Instant::now();
        let back = (0..6).any(|_| trip(&mut tunnel, &socket, port, &packet(60, PEER, 2), Duration::from_millis(400)).is_some());
        assert!(back, "no takeover");
        assert!(began.elapsed() < Duration::from_millis(1500), "slow: {:?}", began.elapsed());
    }

    #[test]
    fn waits_for_a_taken_port() {
        let port = free_port();
        let holder = UdpSocket::bind(("127.0.0.1", port)).unwrap();
        let _server = Server::start(port);
        drop(holder);
        std::thread::sleep(Duration::from_millis(700));
        let (mut tunnel, socket) = (client(), UdpSocket::bind("127.0.0.1:0").unwrap());
        assert!(trip(&mut tunnel, &socket, port, &packet(60, PEER, 1), Duration::from_secs(2)).is_some());
    }

    #[test]
    fn junk_does_not_stop_it() {
        let port = free_port();
        let _server = Server::start(port);
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        for n in 0..600usize { socket.send_to(&vec![(n % 7) as u8; n], ("127.0.0.1", port)).unwrap(); }
        let mut tunnel = client();
        assert!((0..8).any(|_| trip(&mut tunnel, &socket, port, &packet(60, PEER, 1), Duration::from_secs(1)).is_some()));
    }
}

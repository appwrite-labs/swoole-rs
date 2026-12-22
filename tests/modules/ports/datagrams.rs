// SPDX-License-Identifier: Apache-2.0
//! Swoole v6.3.1 core-tests/src/server/dispatch_dgram_crc.cpp, the receive fixtures.
use super::receive_packets;
use crate::fixture::LiveServer;
use crate::hybrid::tests::{Call, PACKETS, calls};
use crate::reactor_entry::{DGRAM_HEAD, DgramPacket, datagram};
use std::ffi::c_long;
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixDatagram;
use swoole_rs_corebase::constants::SocketType::{
    self, SW_SOCK_UDP, SW_SOCK_UDP6, SW_SOCK_UNIX_DGRAM,
};
use swoole_rs_corebase::constants::SocketTypeCode;
use swoole_rs_corebase::net_types::SocketAddress;
use swoole_rs_corebase::{ServerEvent, net_address, sys};

const TYPES: [SocketType; 3] = [SW_SOCK_UDP, SW_SOCK_UDP6, SW_SOCK_UNIX_DGRAM];
const PACKET_SEQUENCE: &[&[u8]] = &[b"", b"after", b"", b"last"];

fn sockets(kind: SocketType) -> (OwnedFd, OwnedFd) {
    if kind == SW_SOCK_UNIX_DGRAM {
        let (server, peer) = UnixDatagram::pair().unwrap();
        server.set_nonblocking(true).unwrap();
        return (server.into(), peer.into());
    }
    let address = if kind == SW_SOCK_UDP6 {
        "[::1]:0"
    } else {
        "127.0.0.1:0"
    };
    let server = UdpSocket::bind(address).unwrap();
    server.set_nonblocking(true).unwrap();
    let peer = UdpSocket::bind(address).unwrap();
    peer.connect(server.local_addr().unwrap()).unwrap();
    (server.into(), peer.into())
}

fn listener(kind: SocketType, fd: i32, dtls: bool) -> LiveServer {
    let mut live = LiveServer::new();
    live.configure_port(|port| {
        port.r#type = kind.raw();
        if dtls {
            port.ssl = true;
            assert!(crate::port_tls::ssl_context_init(port));
            assert!(port.is_dtls());
        }
    });
    let config = live.server().config();
    config.worker_num.set(1);
    assert!(!config.enable_empty_packet.get());
    let slot = live.state().hold_port(0, fd).unwrap();
    slot.set_fd(fd);
    slot.set_socket_type(SocketTypeCode(kind.raw()));
    live
}

fn receive(kind: SocketType, enabled: bool, dtls: bool, input: &[&[u8]], expected: &[&[u8]]) {
    let (server, peer) = sockets(kind);
    let fd = server.as_raw_fd();
    let live = listener(kind, fd, dtls);
    if enabled {
        live.server().config().enable_empty_packet.set(true);
    }
    for data in input {
        assert_eq!(sys::send(peer.as_raw_fd(), data, 0), Some(data.len()));
    }
    drain(&live, fd, expected, 0);
}

fn drain(live: &LiveServer, fd: i32, expected: &[&[u8]], padding: u8) -> Vec<c_long> {
    let mut ready = [libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }];
    assert_eq!(sys::poll(&mut ready, 1000).unwrap(), 1);
    drop(calls());
    PACKETS.with_borrow_mut(Vec::clear);
    let mut buffer = vec![padding; 8192];
    sys::set_errno(libc::EIO);
    assert!(receive_packets(
        live.server(),
        live.reactor(),
        fd,
        &mut buffer
    ));
    let dispatched = calls();
    // A DTLS session would have gone through DtlsAccept.
    assert_eq!(dispatched.len(), expected.len());
    let packets = PACKETS.take();
    assert_eq!(packets.len(), expected.len());
    let mut keys = Vec::new();
    for ((call, bytes), data) in dispatched.iter().zip(&packets).zip(expected) {
        let Call::Dispatch(key, event, len) = call else {
            panic!("unexpected {call:?}")
        };
        assert_eq!(*event, ServerEvent::RecvDgram.code());
        assert_eq!(*len as usize, DGRAM_HEAD + data.len());
        assert_eq!(bytes.len(), *len as usize);
        let (socket_type, _, payload) = datagram(bytes).unwrap();
        assert_eq!(socket_type.0, live.port().r#type);
        assert_eq!(payload, *data);
        if socket_type.known() == Some(SW_SOCK_UNIX_DGRAM) {
            // Rust receives into a separate address. Seed its unused tail too.
            let mut pkt = DgramPacket::from_bytes(bytes.first_chunk().unwrap());
            let mut address = *pkt.socket_addr.addr.as_bytes();
            address[pkt.socket_addr.len as usize..].fill(padding);
            pkt.socket_addr.addr = SocketAddress::from_bytes(&address).addr;
            assert_eq!(pkt.sender(), *key);
        }
        keys.push(*key);
    }
    assert_eq!(sys::recv(fd, &mut [0_u8], libc::MSG_DONTWAIT), None);
    assert_eq!(
        std::io::Error::last_os_error().kind(),
        std::io::ErrorKind::WouldBlock
    );
    keys
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no datagram sockets")]
fn empty_packets_are_dispatched_and_do_not_stop_draining() {
    for kind in TYPES {
        receive(kind, true, false, PACKET_SEQUENCE, PACKET_SEQUENCE);
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no datagram sockets")]
fn empty_packets_are_ignored_by_default_without_stopping_draining() {
    for kind in TYPES {
        receive(kind, false, false, PACKET_SEQUENCE, &[b"after", b"last"]);
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no datagram sockets")]
fn dtls_empty_packets_do_not_create_sessions_or_stop_draining() {
    for kind in [SW_SOCK_UDP, SW_SOCK_UDP6] {
        for enabled in [false, true] {
            receive(kind, enabled, true, &[b"", b""], &[]);
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no datagram sockets")]
fn udp6_dispatch_key_ignores_text_buffer_history_and_source_port() {
    let server = UdpSocket::bind("[::1]:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let fd = server.as_raw_fd();
    let live = listener(SW_SOCK_UDP6, fd, false);
    let mut ports = std::collections::HashSet::new();
    let mut clients = Vec::new();
    for history in [
        "::",
        "2001:db8:1234:5678:9abc:def0:1234:5678",
        "fe80::ffff:1234:5678",
    ] {
        let peer = UdpSocket::bind("[::1]:0").unwrap();
        peer.connect(server.local_addr().unwrap()).unwrap();
        assert_eq!(peer.send(b"ping").unwrap(), 4);
        assert!(ports.insert(peer.local_addr().unwrap().port()));
        let mut address = SocketAddress {
            kind: SW_SOCK_UDP6.raw(),
            ..SocketAddress::default()
        };
        net_address::assign(
            &mut address.addr,
            &mut address.len,
            address.kind,
            history.as_bytes(),
            0,
            |_| unreachable!(),
        )
        .unwrap();
        address.with_host(|text| assert_eq!(text.to_bytes(), history.as_bytes()));
        assert_eq!(drain(&live, fd, &[b"ping"], 0), [0x9bbc_7bc3]);
        clients.push(peer);
    }
    assert_eq!(ports.len(), clients.len());
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no datagram sockets")]
fn unix_dgram_dispatch_key_ignores_padding_and_unnamed_peer_history() {
    use std::mem::DropGuard;
    let dir = std::env::temp_dir().join(format!("sw-dgram-crc-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let dir = DropGuard::new(dir, |dir| {
        _ = std::fs::remove_dir_all(dir);
    });
    let path = dir.join("server");
    let peer_path = dir.join("peer");
    let server = UnixDatagram::bind(&path).unwrap();
    server.set_nonblocking(true).unwrap();
    let fd = server.as_raw_fd();
    let live = listener(SW_SOCK_UNIX_DGRAM, fd, false);
    let peer = UnixDatagram::bind(&peer_path).unwrap();
    let expected = c_long::from(swoole_rs_crc32::crc32(
        peer_path.as_os_str().as_encoded_bytes(),
    ));
    for padding in [0, 0xa5, 0x7f] {
        assert_eq!(peer.send_to(b"ping", &path).unwrap(), 4);
        assert_eq!(drain(&live, fd, &[b"ping"], padding), [expected]);
    }
    let unnamed = UnixDatagram::unbound().unwrap();
    assert_eq!(unnamed.send_to(b"ping", &path).unwrap(), 4);
    assert_eq!(drain(&live, fd, &[b"ping"], 0x7f), [0]);
}

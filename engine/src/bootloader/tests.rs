//! Byte-level fake avrdude clients driving the router, then the emulator.
use super::*;
use crate::emulator::{Command, EmulatorHandle};
use crate::state::board_toml;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn hex_image(name: &str) -> Vec<u8> {
    let t = std::fs::read_to_string(root().join("firmware/out").join(name)).unwrap();
    pinboard_core::hex::load(&t).unwrap()
}

/// Send `cmd`, return everything the router answered.
fn xfer(r: &mut Router, cmd: &[u8]) -> Vec<u8> {
    let o = r.feed(cmd);
    assert!(o.to_usart.is_empty(), "leaked to usart: {:x?}", o.to_usart);
    o.to_port
}

fn ok1(r: &mut Router, cmd: &[u8]) {
    assert_eq!(xfer(r, cmd), [0x14, 0x10], "cmd {cmd:x?}");
}

/// avrdude's opening: two silent probes, then the third GET_SYNC is answered.
fn sync_v1(r: &mut Router) {
    assert!(xfer(r, &[0x30, 0x20]).is_empty());
    assert!(xfer(r, &[0x30, 0x20]).is_empty());
    ok1(r, &[0x30, 0x20]);
}

fn v1_upload(r: &mut Router, image: &[u8]) -> Option<Vec<u8>> {
    sync_v1(r);
    ok1(r, &[0x30, 0x20]);
    assert_eq!(xfer(r, &[0x41, 0x81, 0x20]), [0x14, 0x06, 0x10]);
    let mut dev = vec![0x42];
    dev.extend([0u8; 20]);
    dev.push(0x20);
    ok1(r, &dev);
    ok1(r, &[0x45, 4, 0, 0, 0, 0x20]);
    ok1(r, &[0x50, 0x20]);
    assert_eq!(xfer(r, &[0x75, 0x20]), [0x14, 0x1E, 0x95, 0x0F, 0x10]);
    for (i, page) in image.chunks(128).enumerate() {
        let w = (i * 64) as u16;
        ok1(r, &[0x55, w as u8, (w >> 8) as u8, 0x20]);
        let mut p = vec![0x64, 0, page.len() as u8, b'F'];
        p.extend(page);
        p.push(0x20);
        ok1(r, &p);
    }
    for (i, page) in image.chunks(128).enumerate() {
        let w = (i * 64) as u16;
        ok1(r, &[0x55, w as u8, (w >> 8) as u8, 0x20]);
        let got = xfer(r, &[0x74, 0, page.len() as u8, b'F', 0x20]);
        assert_eq!(got[0], 0x14);
        assert_eq!(&got[1..got.len() - 1], page);
        assert_eq!(*got.last().unwrap(), 0x10);
    }
    let o = r.feed(&[0x51, 0x20]);
    assert_eq!(o.to_port, [0x14, 0x10]);
    o.finished.expect("session finished")
}

fn frame(seq: u8, body: &[u8]) -> Vec<u8> {
    let mut f = vec![0x1B, seq, (body.len() >> 8) as u8, body.len() as u8, 0x0E];
    f.extend(body);
    let c = f.iter().fold(0u8, |a, b| a ^ b);
    f.push(c);
    f
}

fn call(r: &mut Router, seq: u8, body: &[u8]) -> Vec<u8> {
    let out = xfer(r, &frame(seq, body));
    assert_eq!(out[0], 0x1B);
    assert_eq!(out[1], seq);
    let n = ((out[2] as usize) << 8) | out[3] as usize;
    assert_eq!(out.len(), 6 + n);
    assert_eq!(out.iter().fold(0u8, |a, b| a ^ b), 0, "checksum");
    out[5..5 + n].to_vec()
}

fn v2_upload(r: &mut Router, image: &[u8]) -> Option<Vec<u8>> {
    let r1 = call(r, 1, &[0x01]);
    assert_eq!(&r1[3..], b"AVRISP_2");
    let enter = [0x10, 200, 100, 25, 32, 0, 0x53, 3, 0xAC, 0x53, 0, 0];
    assert_eq!(call(r, 2, &enter), [0x10, 0]);
    for (i, want) in [0x1E, 0x98, 0x01].into_iter().enumerate() {
        let rx = call(r, 3, &[0x1D, 4, 4, 0, 0x30, 0, i as u8, 0]);
        assert_eq!(rx[2 + 3], want);
    }
    assert_eq!(call(r, 4, &[0x12, 9, 0, 0xAC, 0x80, 0, 0]), [0x12, 0]);
    for (i, page) in image.chunks(256).enumerate() {
        let w = (i * 128) as u32 | 0x8000_0000;
        let mut a = vec![0x06];
        a.extend(w.to_be_bytes());
        assert_eq!(call(r, 5, &a), [0x06, 0]);
        let mut p = vec![
            0x13,
            (page.len() >> 8) as u8,
            page.len() as u8,
            0xC1,
            10,
            0x40,
            0x4C,
            0x20,
            0,
            0,
        ];
        p.extend(page);
        assert_eq!(call(r, 6, &p), [0x13, 0]);
    }
    for (i, page) in image.chunks(256).enumerate() {
        let w = (i * 128) as u32 | 0x8000_0000;
        let mut a = vec![0x06];
        a.extend(w.to_be_bytes());
        call(r, 7, &a);
        let rd = call(
            r,
            8,
            &[0x14, (page.len() >> 8) as u8, page.len() as u8, 0x20],
        );
        assert_eq!(&rd[2..rd.len() - 1], page);
    }
    let o = r.feed(&frame(9, &[0x11, 1, 1]));
    assert!(!o.to_port.is_empty());
    o.finished.expect("session finished")
}

fn wait_toggles(h: &EmulatorHandle, pin: usize) -> u64 {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let t = h.snapshot().toggles.get(pin).copied().unwrap_or(0);
        if t >= 2 || Instant::now() > end {
            return t;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run_programmed(board: &str, image: Vec<u8>) -> u64 {
    let h = EmulatorHandle::spawn();
    h.send(Command::SetSpeed(100.0));
    h.send(Command::Program {
        board_toml: board_toml(&root(), board),
        image,
    });
    wait_toggles(&h, 13)
}

#[test]
fn uno_full_upload_matches_hex_and_blinks() {
    let want = hex_image("blink_classic_uno.hex");
    let (p, g) = Protocol::for_board("uno").unwrap();
    let mut r = Router::new(p, g);
    let got = v1_upload(&mut r, &want).expect("image");
    assert_eq!(got, want);
    assert!(!r.in_bootloader());
    assert!(run_programmed("uno", got) >= 2, "D13 did not toggle");
}

#[test]
fn mega_full_upload_matches_hex_and_blinks() {
    let want = hex_image("blink_classic_mega2560.hex");
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    let got = v2_upload(&mut r, &want).expect("image");
    assert_eq!(got, want);
    assert!(run_programmed("mega2560", got) >= 2, "D13 did not toggle");
}

fn v1_router() -> Router {
    let (p, g) = Protocol::for_board("uno").unwrap();
    Router::new(p, g)
}

/// Feed `data`, flush the held bytes (idle), return everything that reached USART0.
fn to_usart_after_idle(r: &mut Router, data: &[u8]) -> Vec<u8> {
    let o = r.feed(data);
    assert!(!o.entered && o.to_port.is_empty(), "hijacked: {data:x?}");
    let mut v = o.to_usart;
    v.extend(r.flush_held());
    v
}

#[test]
fn plain_text_with_sync_bytes_goes_to_usart_unchanged() {
    for data in [
        &b"hello 0\n"[..],
        b"0 ",
        b"0 0 ",
        b"value 0 \n",
        b"0 0 x",
        &[0x30, 0x20, 0x30, 0x20, 0x41, 0x20],
        &[0x30, 0x20, 0x50, 0x20],
    ] {
        let mut r = v1_router();
        assert_eq!(to_usart_after_idle(&mut r, data), data, "{data:x?}");
        assert!(!r.in_bootloader());
    }
    // split across reads, in order
    let mut r = v1_router();
    let mut got = r.feed(&[0x30]).to_usart;
    got.extend(r.feed(&[0x20, 0x30]).to_usart);
    got.extend(r.feed(b"z").to_usart);
    got.extend(r.flush_held());
    assert_eq!(got, [0x30, 0x20, 0x30, b'z']);
}

#[test]
fn three_syncs_enter_and_only_last_is_answered() {
    let mut r = v1_router();
    assert_eq!(r.feed(&[0x30, 0x20, 0x30]).to_usart, b"");
    assert!(r.feed(&[0x20]).to_port.is_empty());
    let o = r.feed(&[0x30, 0x20]);
    assert!(o.entered);
    assert_eq!(o.to_port, [0x14, 0x10]);
    assert!(r.abort());
    assert_eq!(r.feed(b"x").to_usart, b"x");
}

#[test]
fn v2_needs_full_valid_sign_on_frame() {
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    let mut bad = frame(1, &[0x01]);
    *bad.last_mut().unwrap() ^= 1;
    let mut got = r.feed(&bad).to_usart;
    got.extend(r.flush_held());
    assert_eq!(got, bad);
    assert!(!r.in_bootloader());
    assert!(r.feed(&frame(1, &[0x01])).entered);
}

#[test]
fn short_spi_multi_and_random_bytes_never_panic() {
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    xfer(&mut r, &frame(1, &[0x01]));
    // body [1D,1,4,0,30]: tx has one byte; must not panic
    assert_eq!(call(&mut r, 2, &[0x1D, 1, 4, 0, 0x30])[0], 0x1D);
    assert_eq!(call(&mut r, 3, &[0x1D, 1, 4, 0, 0x30, 0])[0], 0x1D);
    assert_eq!(call(&mut r, 3, &[0x1D, 1, 4, 0, 0x30, 0, 9, 0])[5], 0);
    // xorshift fuzz through both protocols
    let mut x = 0x2545F491u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as u8
    };
    for board in ["uno", "mega2560"] {
        let (p, g) = Protocol::for_board(board).unwrap();
        for round in 0..300 {
            let mut r = Router::new(p, g);
            if round % 2 == 0 {
                if p == Protocol::V1 {
                    r.feed(&[0x30, 0x20, 0x30, 0x20, 0x30, 0x20]);
                } else {
                    r.feed(&frame(1, &[0x01]));
                }
            }
            for _ in 0..40 {
                let n = (next() % 40) as usize;
                let mut buf: Vec<u8> = (0..n).map(|_| next()).collect();
                if p == Protocol::V2 && next() % 2 == 0 {
                    // structurally valid frame with random body
                    let body: Vec<u8> = (0..(next() % 12)).map(|_| next()).collect();
                    buf = frame(next(), &body);
                }
                r.feed(&buf);
            }
        }
    }
}

#[test]
fn v2_bad_checksum_answers_cksum_error() {
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    xfer(&mut r, &frame(1, &[0x01]));
    let mut f = frame(2, &[0x10, 0]);
    *f.last_mut().unwrap() ^= 0xFF;
    let out = xfer(&mut r, &f);
    assert_eq!(&out[..6], [0x1B, 2, 0, 1, 0x0E, 0xB0]);
    assert_eq!(out.iter().fold(0u8, |a, b| a ^ b), 0);
    assert_eq!(call(&mut r, 3, &[0x7F]), [0x7F, 0xC0]);
}

#[test]
fn v1_unknown_parameter_returns_3() {
    let mut r = v1_router();
    sync_v1(&mut r);
    assert_eq!(xfer(&mut r, &[0x41, 0x99, 0x20]), [0x14, 0x03, 0x10]);
}

#[test]
fn mega_image_above_128k_roundtrips_via_extended_address() {
    let img: Vec<u8> = (0..0x3F000u32)
        .map(|i| (i.wrapping_mul(31) >> 3) as u8)
        .collect();
    let hex = image_to_hex(&img);
    assert!(hex.contains(":020000040003"), "needs 0x30000 segment");
    let want = pinboard_core::hex::load(&hex).unwrap();
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    assert_eq!(v2_upload(&mut r, &want).expect("image"), want);
}

#[test]
fn back_to_back_uploads_and_mid_session_abort() {
    let w = hex_image("blink_classic_uno.hex");
    let mut r = v1_router();
    assert_eq!(v1_upload(&mut r, &w).unwrap(), w);
    assert_eq!(v1_upload(&mut r, &w).unwrap(), w);
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let m = hex_image("blink_classic_mega2560.hex");
    let mut r = Router::new(p, g);
    assert_eq!(v2_upload(&mut r, &m).unwrap(), m);
    assert_eq!(v2_upload(&mut r, &m).unwrap(), m);
    // abort mid-session, then a fresh session starts clean
    let mut r = v1_router();
    sync_v1(&mut r);
    ok1(&mut r, &[0x55, 0, 0, 0x20]);
    assert!(r.abort());
    assert_eq!(v1_upload(&mut r, &w).unwrap(), w);
}

#[test]
fn leave_without_pages_keeps_old_program_and_bad_eop_nosyncs() {
    let (p, g) = Protocol::for_board("uno").unwrap();
    let mut r = Router::new(p, g);
    sync_v1(&mut r);
    assert_eq!(xfer(&mut r, &[0x50, 0x21]), [0x15]);
    let o = r.feed(&[0x51, 0x20]);
    assert_eq!(o.finished, Some(None));
}

#[test]
fn hex_roundtrip() {
    let img: Vec<u8> = (0..70000u32).map(|i| (i * 7) as u8).collect();
    assert_eq!(pinboard_core::hex::load(&image_to_hex(&img)).unwrap(), img);
}

/// Request frames recorded from the real avrdude 8.0.0-arduino1 (`-cwiring -patmega2560 -v`),
/// replayed without avrdude. The IDE-visible failure was the unanswered READ_SIGNATURE_ISP.
#[test]
fn avrdude8_wiring_request_trace_is_answered() {
    let (p, g) = Protocol::for_board("mega2560").unwrap();
    let mut r = Router::new(p, g);
    let o = r.feed(&[0x1b, 0x01, 0x00, 0x01, 0x0e, 0x01, 0x14]);
    assert!(o.entered);
    assert_eq!(&o.to_port[5..8], [0x01, 0x00, 0x08]);
    let enter = [
        0x1b, 0x02, 0x00, 0x0c, 0x0e, 0x10, 0xc8, 0x64, 0x19, 0x20, 0x00, 0x53, 0x03, 0xac, 0x53,
        0x00, 0x00, 0x31,
    ];
    assert_eq!(&xfer(&mut r, &enter)[5..7], [0x10, 0x00]);
    for (i, want) in [0x1E, 0x98, 0x01].into_iter().enumerate() {
        let req = frame(3, &[0x1b, 0x04, 0x30, 0x00, i as u8, 0x00]);
        if i == 0 {
            assert_eq!(
                req,
                [0x1b, 0x03, 0x00, 0x06, 0x0e, 0x1b, 0x04, 0x30, 0x00, 0x00, 0x00, 0x3f]
            );
        }
        assert_eq!(
            call(&mut r, 3, &[0x1b, 0x04, 0x30, 0x00, i as u8, 0x00]),
            [0x1b, 0, want, 0]
        );
    }
    // fuses and lock via READ_FUSE_ISP / READ_LOCK_ISP
    assert_eq!(
        call(&mut r, 4, &[0x18, 0x04, 0x50, 0x00, 0x00, 0x00])[2],
        0xFF
    );
    assert_eq!(
        call(&mut r, 4, &[0x18, 0x04, 0x58, 0x08, 0x00, 0x00])[2],
        0xD8
    );
    assert_eq!(
        call(&mut r, 4, &[0x18, 0x04, 0x50, 0x08, 0x00, 0x00])[2],
        0xFD
    );
    assert_eq!(
        call(&mut r, 4, &[0x1a, 0x04, 0x58, 0x00, 0x00, 0x00])[2],
        0xCF
    );
    assert_eq!(call(&mut r, 5, &[0x03, 0x91])[..2], [0x03, 0x00]);
    assert_eq!(call(&mut r, 5, &[0x03, 0x90])[2], 0x0F);
    // short ISP read must not panic
    assert_eq!(call(&mut r, 6, &[0x1b, 0x04])[0], 0x1b);
}

/// Request bytes recorded from avrdude 8.0.0-arduino1 (`-carduino -patmega328p -v`).
#[test]
fn avrdude8_arduino_request_trace_is_answered() {
    let (p, g) = Protocol::for_board("uno").unwrap();
    let mut r = Router::new(p, g);
    r.feed(&[0x30, 0x20, 0x30, 0x20]);
    let o = r.feed(&[0x30, 0x20]);
    assert_eq!(o.to_port, [0x14, 0x10]);
    assert_eq!(xfer(&mut r, &[0x41, 0x81, 0x20]), [0x14, 0x06, 0x10]);
    assert_eq!(xfer(&mut r, &[0x41, 0x82, 0x20]), [0x14, 0x04, 0x10]);
    let dev = [
        0x42, 0x86, 0x00, 0x00, 0x01, 0x01, 0x01, 0x01, 0x03, 0x00, 0x00, 0xff, 0xff, 0x00, 0x80,
        0x04, 0x00, 0x00, 0x00, 0x80, 0x00, 0x20,
    ];
    assert_eq!(xfer(&mut r, &dev), [0x14, 0x10]);
    assert_eq!(
        xfer(&mut r, &[0x45, 0x05, 0x04, 0xd7, 0xc2, 0x01, 0x20]),
        [0x14, 0x10]
    );
    assert_eq!(xfer(&mut r, &[0x50, 0x20]), [0x14, 0x10]);
    assert_eq!(xfer(&mut r, &[0x75, 0x20]), [0x14, 0x1e, 0x95, 0x0f, 0x10]);
    assert_eq!(xfer(&mut r, &[0x55, 0xc0, 0x01, 0x20]), [0x14, 0x10]);
    assert_eq!(xfer(&mut r, &[0x74, 0x00, 0x80, 0x46, 0x20]).len(), 130);
    assert!(r.feed(&[0x51, 0x20]).finished.is_some());
}

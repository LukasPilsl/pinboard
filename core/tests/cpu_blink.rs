//! Hand-assembled blink-like program on the Uno and Mega configurations,
//! loaded through the Intel HEX path.
use pinboard_core::board::Board;
use pinboard_core::cpu::Cpu;
use pinboard_core::hex;

const PORTB: usize = 0x25;

// 0: LDI r16,0x20   1: OUT DDRB(4),r16
// 2: SBI PORTB(5),5 3: LDI r17,3  4: DEC r17  5: BRNE -2  6: CBI PORTB,5  7: RJMP -6
const PROGRAM: [u16; 8] = [
    0xE200, 0xB904, 0x9A2D, 0xE013, 0x951A, 0xF7F1, 0x982D, 0xCFFA,
];
// Cycles: setup 2; per iteration SBI 2 + LDI 1 + (DEC+BRNE: 3+3+2) + CBI 2 + RJMP 2 = 15.
const SETUP: u64 = 2;
const ITER: u64 = 15;

fn to_hex(words: &[u16]) -> String {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut out = String::new();
    for (i, chunk) in bytes.chunks(16).enumerate() {
        let mut rec = vec![chunk.len() as u8, ((i * 16) >> 8) as u8, (i * 16) as u8, 0];
        rec.extend_from_slice(chunk);
        let sum = rec.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        rec.push(0u8.wrapping_sub(sum));
        out.push(':');
        for b in rec {
            out.push_str(&format!("{b:02X}"));
        }
        out.push('\n');
    }
    out.push_str(":00000001FF\n");
    out
}

fn blink(mut cpu: Cpu) {
    let image = hex::load(&to_hex(&PROGRAM)).unwrap();
    cpu.load_flash(&image).unwrap();
    for n in 0..5u64 {
        // run until just after SBI
        while cpu.pc != 3 {
            cpu.step().unwrap();
        }
        assert_eq!(cpu.cycles, SETUP + ITER * n + 2, "after SBI, iteration {n}");
        assert_eq!(cpu.data[PORTB] & 0x20, 0x20);
        // run until the RJMP lands back on the loop head
        while cpu.pc != 2 {
            cpu.step().unwrap();
        }
        assert_eq!(cpu.cycles, SETUP + ITER * (n + 1), "iteration {n}");
        assert_eq!(cpu.data[PORTB] & 0x20, 0, "bit cleared after CBI");
        assert_eq!(cpu.reg(17), 0);
    }
    assert_eq!(cpu.data[0x24], 0x20, "DDRB");
}

fn board(name: &str) -> Board {
    let path = format!("{}/../boards/{name}/board.toml", env!("CARGO_MANIFEST_DIR"));
    Board::load(path).unwrap()
}

#[test]
fn blink_on_uno() {
    let cpu = Cpu::new(&board("uno")).unwrap();
    assert_eq!(cpu.data.len(), 0x900);
    blink(cpu);
}

#[test]
fn blink_on_mega() {
    let cpu = Cpu::new(&board("mega2560")).unwrap();
    assert_eq!(cpu.data.len(), 0x2200);
    assert_eq!(cpu.config.pc_bytes, 3);
    blink(cpu);
}

#[test]
fn program_too_large() {
    let mut cpu = Cpu::new(&board("uno")).unwrap();
    assert!(cpu.load_flash(&vec![0u8; 32769]).is_err());
}

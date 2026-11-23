use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::regmap_atmega2560 as m2560;
use pinboard_core::mcu::regmap_atmega328p as m328;
use pinboard_core::mcu::usart::{Usart, UsartHandle, UsartVariant};
use pinboard_core::mcu::Mcu;

const TXEN: u8 = 1 << 3;
const RXEN: u8 = 1 << 4;
const UDRIE: u8 = 1 << 5;
const TXCIE: u8 = 1 << 6;
const RXCIE: u8 = 1 << 7;
const TXC: u8 = 1 << 6;
const UDRE: u8 = 1 << 5;
const DOR: u8 = 1 << 3;
const RXC: u8 = 1 << 7;
const UCSZ2: u8 = 1 << 2;
const TXB8: u8 = 1;

fn setup328() -> (Mcu, UsartHandle) {
    let (u, h) = Usart::new_with_handle(0, UsartVariant::Atmega328p);
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.load_flash(&[0xFF, 0xCF]).unwrap(); // rjmp .-2
    cpu.set_sp(0x8FF);
    (Mcu::new(cpu, vec![Box::new(u)]).unwrap(), h)
}

fn setup2560_usart3() -> (Mcu, UsartHandle) {
    let (u, h) = Usart::new_with_handle(3, UsartVariant::Atmega2560);
    let mut cpu = Cpu::from_config(McuConfig::atmega2560());
    cpu.load_flash(&[0xFF, 0xCF]).unwrap();
    cpu.set_sp(0x21FF);
    (Mcu::new(cpu, vec![Box::new(u)]).unwrap(), h)
}

fn run(m: &mut Mcu, cycles: u64) {
    m.run_cycles(cycles).unwrap();
}

#[test]
fn tx_9600_exact_timing() {
    let (mut m, h) = setup328();
    m.cpu.write_data(m328::UBRR0L, 103);
    m.cpu.write_data(m328::UCSR0B, TXEN);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & UDRE, UDRE);
    m.cpu.write_data(m328::UDR0, b'A');
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & UDRE, 0);
    m.step().unwrap(); // NOP: byte moves to the shift register
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & UDRE, UDRE);
    let frame = 104 * 16 * 10; // 16640 cycles (~16667 at exactly 9600 baud)
    run(&mut m, frame - 4);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & TXC, 0);
    assert!(h.take_tx().is_empty());
    run(&mut m, 2);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & TXC, TXC);
    let f = h.take_tx_frames();
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].data, f[0].cycle), (b'A' as u16, frame));
    m.cpu.write_data(m328::UCSR0A, TXC); // write 1 clears TXC
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & TXC, 0);
    assert_eq!(h.tx_frames_total(), 1);
}

#[test]
fn tx_u2x_and_back_to_back() {
    let (mut m, h) = setup328();
    m.cpu.write_data(m328::UBRR0L, 12);
    m.cpu.write_data(m328::UCSR0A, 2); // U2X
    m.cpu.write_data(m328::UCSR0B, TXEN);
    m.cpu.write_data(m328::UDR0, 1);
    m.step().unwrap();
    m.cpu.write_data(m328::UDR0, 2); // buffered while 1 shifts
    let frame = 13 * 8 * 10;
    run(&mut m, 2 * frame);
    let f = h.take_tx_frames();
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].cycle, frame);
    assert_eq!(f[1].cycle, 2 * frame);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & TXC, TXC);
}

#[test]
fn tx_interrupts() {
    let (mut m, _h) = setup328();
    m.cpu.write_data(m328::UBRR0L, 0);
    m.cpu.write_data(m328::UCSR0B, TXEN | UDRIE | TXCIE);
    assert!(m.with_irq(|i| i.is_pending(m328::VEC_USART_UDRE)));
    m.cpu.write_data(m328::UDR0, 7);
    assert!(!m.with_irq(|i| i.is_pending(m328::VEC_USART_UDRE)));
    m.step().unwrap();
    assert!(m.with_irq(|i| i.is_pending(m328::VEC_USART_UDRE)));
    m.cpu.write_data(m328::UDR0, 8); // ISR-like refill clears the level flag
    assert!(!m.with_irq(|i| i.is_pending(m328::VEC_USART_UDRE)));
    run(&mut m, 16 * 10 * 2 + 4);
    assert!(m.with_irq(|i| i.is_pending(m328::VEC_USART_TX)));
    m.cpu.write_data(m328::UCSR0A, TXC);
    assert!(!m.with_irq(|i| i.is_pending(m328::VEC_USART_TX)));
}

#[test]
fn rx_fifo_overrun() {
    let (mut m, h) = setup328();
    m.cpu.write_data(m328::UBRR0L, 0);
    m.cpu.write_data(m328::UCSR0B, RXEN | RXCIE);
    let frame = 16 * 10;
    h.push_rx(&[10, 20, 30]);
    run(&mut m, frame - 4);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & RXC, 0);
    run(&mut m, 8);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & RXC, RXC);
    assert!(m.with_irq(|i| i.is_pending(m328::VEC_USART_RX)));
    run(&mut m, 2 * frame);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & DOR, DOR);
    assert_eq!(m.cpu.read_data(m328::UDR0), 10);
    assert_eq!(m.cpu.read_data(m328::UDR0), 20);
    assert_eq!(m.cpu.read_data(m328::UCSR0A) & (RXC | DOR), 0);
    assert!(!m.with_irq(|i| i.is_pending(m328::VEC_USART_RX)));
    assert_eq!(m.cpu.read_data(m328::UDR0), 0); // empty read never panics
}

#[test]
fn mega_usart3_own_addresses() {
    let (mut m, h) = setup2560_usart3();
    m.cpu.write_data(m2560::UBRR3L, 0);
    m.cpu.write_data(m2560::UCSR3B, TXEN | UDRIE);
    assert!(m.with_irq(|i| i.is_pending(m2560::VEC_USART3_UDRE)));
    m.cpu.write_data(m2560::UDR3, 0x55);
    run(&mut m, 200);
    assert_eq!(h.take_tx(), vec![0x55]);
    assert_eq!(m.cpu.read_data(m2560::UBRR3L), 0);
}

#[test]
fn frame_formats_8e2_and_9bit() {
    let (mut m, h) = setup328();
    m.cpu.write_data(m328::UBRR0L, 0);
    // 8E2: even parity, 2 stop bits, 8 data bits = 1+8+1+2 = 12 bits
    m.cpu.write_data(m328::UCSR0C, 0x20 | 0x08 | 0x06);
    m.cpu.write_data(m328::UCSR0B, TXEN);
    let t0 = m.cpu.cycles;
    m.cpu.write_data(m328::UDR0, 0xAA);
    run(&mut m, 1000);
    let f = h.take_tx_frames();
    assert_eq!(f[0].cycle - t0, 16 * 12);
    // 9-bit (UCSZ=7), TXB8 set: 1+9+1 = 11 bits
    m.cpu.write_data(m328::UCSR0C, 0x06);
    m.cpu.write_data(m328::UCSR0B, TXEN | UCSZ2 | TXB8);
    let t0 = m.cpu.cycles;
    m.cpu.write_data(m328::UDR0, 0x34);
    run(&mut m, 1000);
    let f = h.take_tx_frames();
    assert_eq!(f[0].data, 0x134);
    assert_eq!(f[0].cycle - t0, 16 * 11);
    // 5-bit frame: 1+5+1 = 7 bits
    m.cpu.write_data(m328::UCSR0C, 0x00);
    m.cpu.write_data(m328::UCSR0B, TXEN);
    let t0 = m.cpu.cycles;
    m.cpu.write_data(m328::UDR0, 0xFF);
    run(&mut m, 1000);
    let f = h.take_tx_frames();
    assert_eq!(f[0].data, 0x1F);
    assert_eq!(f[0].cycle - t0, 16 * 7);
}

#[test]
fn any_register_value_no_panic() {
    let (mut m, _h) = setup328();
    for a in 0xC0..=0xC6u16 {
        for v in [0u8, 0x55, 0xFF] {
            m.cpu.write_data(a, v);
            let _ = m.cpu.read_data(a);
            run(&mut m, 50);
        }
    }
}

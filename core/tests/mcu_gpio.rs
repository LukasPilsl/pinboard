use pinboard_core::board::Board;
use pinboard_core::cpu::{flag, Cpu, McuConfig};
use pinboard_core::mcu::gpio::Gpio;
use pinboard_core::mcu::{regmap_atmega2560 as m2560, regmap_atmega328p as m328, Mcu, PinEvent};

const NOP: u16 = 0x0000;
const RJMP_SELF: u16 = 0xCFFF;
const SEI: u16 = 0x9478;
const RETI: u16 = 0x9518;

fn board(name: &str) -> Board {
    let path = format!("{}/../boards/{name}/board.toml", env!("CARGO_MANIFEST_DIR"));
    Board::load(path).unwrap()
}

/// Uno (ATmega328P) with `prog` at word 0 and NOPs elsewhere.
fn uno_with(prog: &[u16]) -> Mcu {
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.flash.fill(NOP); // erased flash is 0xFFFF (illegal)
    cpu.flash[..prog.len()].copy_from_slice(prog);
    Mcu::new(cpu, vec![Box::new(Gpio::new(&board("uno")).unwrap())]).unwrap()
}

fn mega_with(prog: &[u16]) -> Mcu {
    let mut cpu = Cpu::from_config(McuConfig::atmega2560());
    cpu.flash.fill(NOP);
    cpu.flash[..prog.len()].copy_from_slice(prog);
    Mcu::new(cpu, vec![Box::new(Gpio::new(&board("mega2560")).unwrap())]).unwrap()
}

fn uno() -> Mcu {
    uno_with(&[NOP])
}

fn ext(m: &Mcu, pin: u8, level: Option<bool>) {
    m.with_pins(|p| p.set_external(pin, level));
}

fn pin(m: &Mcu, pin: u8) -> bool {
    m.with_pins(|p| p.read_pin(pin))
}

fn pending(m: &Mcu, vector: u8) -> bool {
    m.with_irq(|i| i.is_pending(vector))
}

fn events(m: &Mcu) -> Vec<PinEvent> {
    m.with_pins(|p| p.drain_events())
}

#[test]
fn ddr_and_port_writes_emit_pin_events() {
    let mut m = uno();
    m.cpu.write_data(m328::DDRB, 0x01); // D8 = PB0 becomes output, PORT low
    assert_eq!(
        events(&m),
        [PinEvent {
            pin: 8,
            driven: Some(false)
        }]
    );
    m.cpu.write_data(m328::PORTB, 0x01);
    assert_eq!(
        events(&m),
        [PinEvent {
            pin: 8,
            driven: Some(true)
        }]
    );
    assert!(pin(&m, 8));
    m.cpu.write_data(m328::DDRB, 0x00); // back to input: hi-Z event
    assert_eq!(
        events(&m),
        [PinEvent {
            pin: 8,
            driven: None
        }]
    );
    // Reads return what was written.
    assert_eq!(m.cpu.read_data(m328::DDRB), 0x00);
    assert_eq!(m.cpu.read_data(m328::PORTB), 0x01);
}

#[test]
fn pin_write_toggles_port_regardless_of_ddr() {
    let mut m = uno();
    m.cpu.write_data(m328::PORTB, 0x02);
    m.cpu.write_data(m328::PINB, 0x03); // toggles PB0 and PB1
    assert_eq!(m.cpu.read_data(m328::PORTB), 0x01);
    m.cpu.write_data(m328::DDRB, 0x01);
    m.cpu.write_data(m328::PINB, 0x01); // output bit toggles too
    assert_eq!(m.cpu.read_data(m328::PORTB), 0x00);
    assert!(!pin(&m, 8));
}

#[test]
fn pullup_on_floating_input() {
    let mut m = uno();
    m.cpu.write_data(m328::PORTD, 0x04); // D2 input with pull-up
    assert_eq!(m.cpu.read_data(m328::PIND) & 0x04, 0x04);
    assert!(pin(&m, 2));
    m.cpu.write_data(m328::PORTD, 0x00);
    assert_eq!(m.cpu.read_data(m328::PIND) & 0x04, 0x00);
}

#[test]
fn input_follows_external_level() {
    let mut m = uno();
    m.cpu.write_data(m328::PORTD, 0x04); // pull-up present, but external low wins
    ext(&m, 2, Some(false));
    assert_eq!(m.cpu.read_data(m328::PIND) & 0x04, 0x00);
    ext(&m, 2, Some(true));
    assert_eq!(m.cpu.read_data(m328::PIND) & 0x04, 0x04);
    ext(&m, 2, None);
    assert_eq!(
        m.cpu.read_data(m328::PIND) & 0x04,
        0x04,
        "floating: pull-up"
    );
}

#[test]
fn unmapped_port_bits_read_port_bit() {
    let mut m = uno();
    // PB6/PB7 (XTAL pins) have no Arduino pin on the Uno.
    m.cpu.write_data(m328::PORTB, 0x40);
    assert_eq!(m.cpu.read_data(m328::PINB) & 0x40, 0x40);
    m.cpu.write_data(m328::PORTB, 0x00);
    assert_eq!(m.cpu.read_data(m328::PINB) & 0x40, 0x00);
}

#[test]
fn port_addresses_on_uno_and_mega() {
    let mut m = mega_with(&[NOP]);
    // Mega: PORTJ at 0x105, PJ0 = D15.
    m.cpu.write_data(m2560::DDRJ, 0x01);
    m.cpu.write_data(m2560::PORTJ, 0x01);
    assert!(events(&m).contains(&PinEvent {
        pin: 15,
        driven: Some(true)
    }));
    assert_eq!(m.cpu.read_data(m2560::PINJ) & 1, 1);
    // PORTL at 0x10B, PL0 = D49; PORTA at 0x22, PA0 = D22.
    m.cpu.write_data(m2560::DDRL, 0x01);
    m.cpu.write_data(m2560::PORTL, 0x01);
    assert!(events(&m).contains(&PinEvent {
        pin: 49,
        driven: Some(true)
    }));
    m.cpu.write_data(m2560::PORTA, 0x01);
    m.cpu.write_data(m2560::DDRA, 0x01);
    assert!(events(&m).contains(&PinEvent {
        pin: 22,
        driven: Some(true)
    }));
    assert_eq!(m.cpu.read_data(m2560::PINA) & 1, 1);
}

#[test]
fn int0_falling_edge_on_uno_d2() {
    let mut m = uno();
    m.cpu.write_data(m328::EICRA, 0b10); // ISC01=1, ISC00=0: falling
    m.cpu.write_data(m328::EIMSK, 0b01);
    ext(&m, 2, Some(true));
    m.step().unwrap(); // baseline
    assert!(!pending(&m, m328::VEC_INT0));
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert!(pending(&m, m328::VEC_INT0));
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b01);
    // Rising edge does not raise again.
    ext(&m, 2, Some(true));
    m.step().unwrap();
    assert_eq!(
        m.cpu.read_data(m328::EIFR),
        0b01,
        "flag stays until cleared"
    );
    // Clear by writing 1; writing 0 changes nothing.
    m.cpu.write_data(m328::EIFR, 0b00);
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b01);
    m.cpu.write_data(m328::EIFR, 0b01);
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b00);
    m.step().unwrap();
    assert!(
        !pending(&m, m328::VEC_INT0),
        "cleared flag drops the request"
    );
}

#[test]
fn int0_rising_and_any_change_on_uno_d2() {
    let mut m = uno();
    m.cpu.write_data(m328::EICRA, 0b11); // rising
    m.cpu.write_data(m328::EIMSK, 0b01);
    ext(&m, 2, Some(false));
    m.step().unwrap();
    ext(&m, 2, Some(true));
    m.step().unwrap();
    assert!(pending(&m, m328::VEC_INT0));
    m.cpu.write_data(m328::EIFR, 0b01);
    m.step().unwrap();
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::EIFR), 0, "falling edge ignored");

    // Any logical change (ISC01=0, ISC00=1).
    m.cpu.write_data(m328::EICRA, 0b01);
    m.cpu.write_data(m328::EIFR, 0b01);
    m.step().unwrap();
    ext(&m, 2, Some(true));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b01);
    m.cpu.write_data(m328::EIFR, 0b01);
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b01);
}

#[test]
fn int0_low_level_has_no_flag() {
    let mut m = uno();
    m.cpu.write_data(m328::EICRA, 0b00);
    m.cpu.write_data(m328::EIMSK, 0b01);
    ext(&m, 2, Some(true));
    m.step().unwrap();
    assert!(!pending(&m, m328::VEC_INT0));
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert!(pending(&m, m328::VEC_INT0));
    assert_eq!(m.cpu.read_data(m328::EIFR), 0, "level mode sets no flag");
    ext(&m, 2, Some(true));
    m.step().unwrap();
    assert!(!pending(&m, m328::VEC_INT0), "request follows the level");
}

#[test]
fn flag_without_enable_is_held_until_enabled() {
    let mut m = uno();
    m.cpu.write_data(m328::EICRA, 0b10); // falling
    ext(&m, 2, Some(true));
    m.step().unwrap();
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::EIFR), 0b01, "flag set while disabled");
    assert!(!pending(&m, m328::VEC_INT0));
    m.cpu.write_data(m328::EIMSK, 0b01);
    m.step().unwrap();
    assert!(
        pending(&m, m328::VEC_INT0),
        "enabling exposes the held flag"
    );
}

#[test]
fn int0_on_uno_only_bit0_and_bit1_exist() {
    let mut m = uno();
    m.cpu.write_data(m328::EIMSK, 0xFF);
    assert_eq!(m.cpu.read_data(m328::EIMSK), 0b11);
    m.cpu.write_data(m328::EIFR, 0xFF);
    assert_eq!(m.cpu.read_data(m328::EIFR), 0);
}

#[test]
fn int4_on_mega_d2_falling_edge() {
    let mut m = mega_with(&[NOP]);
    // D2 is PE4 = INT4 (EICRB bits 1:0, EIMSK bit 4).
    m.cpu.write_data(m2560::EICRB, 0b10);
    m.cpu.write_data(m2560::EIMSK, 1 << 4);
    ext(&m, 2, Some(true));
    m.step().unwrap();
    ext(&m, 2, Some(false));
    m.step().unwrap();
    assert!(pending(&m, m2560::VEC_INT4));
    assert_eq!(m.cpu.read_data(m2560::EIFR), 1 << 4);
    assert!(!pending(&m, m2560::VEC_INT0));
}

#[test]
fn int0_on_mega_d21() {
    let mut m = mega_with(&[NOP]);
    // D21 is PD0 = INT0 (EICRA bits 1:0).
    m.cpu.write_data(m2560::EICRA, 0b11); // rising
    m.cpu.write_data(m2560::EIMSK, 0xFF);
    ext(&m, 21, Some(false));
    m.step().unwrap();
    ext(&m, 21, Some(true));
    m.step().unwrap();
    assert!(pending(&m, m2560::VEC_INT0));
    assert_eq!(m.cpu.read_data(m2560::EIFR), 1);
    // Mega EIFR/EIMSK have 8 lines.
    m.cpu.write_data(m2560::EIFR, 0xFF);
    assert_eq!(m.cpu.read_data(m2560::EIFR), 0);
}

#[test]
fn pin_change_on_uno_d8_masked() {
    let mut m = uno();
    m.cpu.write_data(m328::PCICR, 0b001); // group 0 (port B)
    m.cpu.write_data(m328::PCMSK0, 0b001); // PCINT0 = D8 only
    ext(&m, 8, Some(false));
    ext(&m, 9, Some(false));
    m.step().unwrap();
    ext(&m, 9, Some(true)); // D9 is masked out
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::PCIFR), 0);
    assert!(!pending(&m, m328::VEC_PCINT0));
    ext(&m, 8, Some(true));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m328::PCIFR), 0b001);
    assert!(pending(&m, m328::VEC_PCINT0));
    m.cpu.write_data(m328::PCIFR, 0b001);
    m.step().unwrap();
    assert!(!pending(&m, m328::VEC_PCINT0));
}

#[test]
fn pin_change_flag_held_while_group_disabled() {
    let mut m = uno();
    m.cpu.write_data(m328::PCMSK2, 0xFF); // PD0..7; group 2 (PCICR bit 2) still disabled
    ext(&m, 0, Some(false)); // D0 = PD0
    m.step().unwrap();
    ext(&m, 0, Some(true));
    m.step().unwrap();
    assert_eq!(
        m.cpu.read_data(m328::PCIFR),
        0b100,
        "flag set regardless of PCIE"
    );
    assert!(!pending(&m, m328::VEC_PCINT2));
    m.cpu.write_data(m328::PCICR, 0b100);
    m.step().unwrap();
    assert!(
        pending(&m, m328::VEC_PCINT2),
        "enabling exposes the held flag"
    );
}

#[test]
fn mega_pcint8_is_pe0_d0() {
    // PCINT8 = PE0 (D0) is bit 0 of PCMSK1 / PCIF1.
    let mut m = mega_with(&[NOP]);
    m.cpu.write_data(m2560::PCICR, 0b010); // group 1
    m.cpu.write_data(m2560::PCMSK1, 0x01);
    ext(&m, 0, Some(false));
    m.step().unwrap();
    ext(&m, 0, Some(true));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m2560::PCIFR), 0b010);
    assert!(pending(&m, m2560::VEC_PCINT1));
}

#[test]
fn mega_pcint9_is_pj0_d15() {
    // PCINT9 = PJ0 (D15) is bit 1 of PCMSK1 (bit 0 is PCINT8 = PE0).
    let mut m = mega_with(&[NOP]);
    m.cpu.write_data(m2560::PCICR, 0b010);
    m.cpu.write_data(m2560::PCMSK1, 0x02);
    ext(&m, 15, Some(false));
    m.step().unwrap();
    ext(&m, 15, Some(true));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m2560::PCIFR), 0b010);
    assert!(pending(&m, m2560::VEC_PCINT1));
}

#[test]
fn mega_d15_not_masked_by_pcint8_only() {
    // Only PCINT8 (PE0) enabled: a change on PJ0 (D15) must not set the flag.
    let mut m = mega_with(&[NOP]);
    m.cpu.write_data(m2560::PCICR, 0b010);
    m.cpu.write_data(m2560::PCMSK1, 0x01);
    ext(&m, 15, Some(false));
    m.step().unwrap();
    ext(&m, 15, Some(true));
    m.step().unwrap();
    assert_eq!(m.cpu.read_data(m2560::PCIFR), 0);
    assert!(!pending(&m, m2560::VEC_PCINT1));
}

#[test]
fn pcmsk_reserved_bits_read_zero() {
    let mut m = uno();
    m.cpu.write_data(m328::PCMSK1, 0xFF);
    assert_eq!(
        m.cpu.read_data(m328::PCMSK1),
        0x7F,
        "328P PC7 does not exist"
    );
    m.cpu.write_data(m328::PCICR, 0xFF);
    assert_eq!(m.cpu.read_data(m328::PCICR), 0b111);
}

#[test]
fn isr_entry_clears_int0_flag() {
    // SEI; loop. Vector INT0 (word 2) is RETI.
    let mut flash = vec![NOP; 8];
    flash[0] = SEI;
    flash[1] = RJMP_SELF;
    flash[2] = RETI;
    let mut m = uno_with(&flash);
    m.cpu.write_data(m328::EICRA, 0b10);
    m.cpu.write_data(m328::EIMSK, 0b01);
    ext(&m, 2, Some(true));
    m.step().unwrap(); // SEI (baseline sample)
    ext(&m, 2, Some(false));
    m.step().unwrap(); // RJMP: edge, request raised in the tick
    assert_eq!(m.step().unwrap(), 4, "interrupt entry");
    assert_eq!(m.cpu.pc, 2, "INT0 vector");
    assert!(!m.cpu.flag(flag::I));
    assert_eq!(
        m.cpu.read_data(m328::EIFR),
        0,
        "flag cleared on acknowledge"
    );
}

#[test]
fn isr_entry_clears_pcint_flag() {
    // SEI; loop. PCINT0 vector (word 6) is RETI.
    let mut flash = vec![NOP; 8];
    flash[0] = SEI;
    flash[1] = RJMP_SELF;
    flash[6] = RETI;
    let mut m = uno_with(&flash);
    m.cpu.write_data(m328::PCICR, 0b001);
    m.cpu.write_data(m328::PCMSK0, 0b001);
    ext(&m, 8, Some(false));
    m.step().unwrap();
    ext(&m, 8, Some(true));
    m.step().unwrap();
    assert_eq!(m.step().unwrap(), 4);
    assert_eq!(m.cpu.pc, 6, "PCINT0 vector");
    assert_eq!(m.cpu.read_data(m328::PCIFR), 0);
}

#[test]
fn ddr_write_sets_pullup_and_port_drives() {
    let mut m = uno();
    m.cpu.write_data(m328::PORTC, 0x01); // A0 input with pull-up
    assert!(pin(&m, 14));
    m.cpu.write_data(m328::DDRC, 0x01); // now an output, PORT high
    assert!(pin(&m, 14));
    m.cpu.write_data(m328::PORTC, 0x00);
    assert!(!pin(&m, 14));
}

#[test]
fn reset_clears_registers_and_pins() {
    let mut m = uno();
    m.cpu.write_data(m328::DDRB, 0x01);
    m.cpu.write_data(m328::PORTB, 0x01);
    m.cpu.write_data(m328::EIMSK, 0b01);
    m.reset();
    assert_eq!(m.cpu.read_data(m328::DDRB), 0);
    assert_eq!(m.cpu.read_data(m328::PORTB), 0);
    assert_eq!(m.cpu.read_data(m328::EIMSK), 0);
    assert!(!pin(&m, 8));
}

#[test]
fn register_writes_never_panic() {
    for mut m in [uno(), mega_with(&[NOP])] {
        let end = m.cpu.config.ext_io_end;
        for addr in 0x20..=end {
            for v in [0x00u8, 0xFF, 0xA5, 0x5A] {
                m.cpu.write_data(addr, v);
                let _ = m.cpu.read_data(addr);
            }
        }
        m.run_cycles(20).unwrap();
    }
}

#[test]
fn unknown_mcu_is_an_error() {
    let mut b = board("uno");
    b.mcu = "ATtiny85".into();
    assert!(Gpio::new(&b).is_err());
}

use pinboard_core::board::{Board, I2cFunction, Pin, PwmChannel, SpiFunction, UartRole};

fn load() -> Board {
    let path = format!("{}/../boards/uno/board.toml", env!("CARGO_MANIFEST_DIR"));
    Board::load(&path).expect("uno board.toml must load and validate")
}

fn pin<'a>(b: &'a Board, name: &str) -> &'a Pin {
    b.pins
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no pin {name}"))
}

#[test]
fn counts_clock_and_memory() {
    let b = load();
    assert_eq!((b.digital_pins, b.analog_pins), (14, 6));
    assert_eq!(b.pins.len(), 20);
    assert_eq!(b.clock_hz, Some(16_000_000));
    assert_eq!(b.uarts, Some(1));
    let m = b.memory.as_ref().expect("memory table");
    assert_eq!(m.flash_bytes, Some(32768));
    assert_eq!(m.sram_bytes, Some(2048));
    assert_eq!(m.eeprom_bytes, Some(1024));
    assert!(!b.is_unverified("pins"));
}

#[test]
fn analog_pins_follow_digital_indexes() {
    let b = load();
    for ch in 0..6u8 {
        let p = pin(&b, &format!("A{ch}"));
        assert_eq!(p.digital, 14 + u32::from(ch), "A{ch}");
        assert_eq!(p.analog, Some(ch), "A{ch}");
    }
}

#[test]
fn port_and_bit() {
    let b = load();
    let d13 = pin(&b, "D13");
    assert_eq!((d13.port.as_str(), d13.bit), ("B", 5));
    assert_eq!(pin(&b, "D0").port, "D");
    assert_eq!(pin(&b, "D0").bit, 0);
    assert_eq!(pin(&b, "D1").port, "D");
    assert_eq!(pin(&b, "D1").bit, 1);
}

#[test]
fn six_pwm_pins_with_timers() {
    let b = load();
    assert_eq!(b.pins.iter().filter(|p| p.pwm.is_some()).count(), 6);
    let want = [
        ("D3", 2u8, PwmChannel::B),
        ("D5", 0, PwmChannel::B),
        ("D6", 0, PwmChannel::A),
        ("D9", 1, PwmChannel::A),
        ("D10", 1, PwmChannel::B),
        ("D11", 2, PwmChannel::A),
    ];
    for (name, timer, channel) in want {
        let w = pin(&b, name)
            .pwm
            .as_ref()
            .unwrap_or_else(|| panic!("{name} has no pwm"));
        assert_eq!((w.timer, w.channel), (timer, channel), "{name}");
    }
}

#[test]
fn uart_on_d0_d1() {
    let b = load();
    let rx = pin(&b, "D0").uart.as_ref().expect("D0 uart");
    assert_eq!((rx.n, rx.role), (0, UartRole::Rx));
    let tx = pin(&b, "D1").uart.as_ref().expect("D1 uart");
    assert_eq!((tx.n, tx.role), (0, UartRole::Tx));
}

#[test]
fn spi_pins() {
    let b = load();
    assert_eq!(pin(&b, "D10").spi, Some(SpiFunction::Ss));
    assert_eq!(pin(&b, "D11").spi, Some(SpiFunction::Mosi));
    assert_eq!(pin(&b, "D12").spi, Some(SpiFunction::Miso));
    assert_eq!(pin(&b, "D13").spi, Some(SpiFunction::Sck));
}

#[test]
fn i2c_pins_on_a4_a5() {
    let b = load();
    let sda = pin(&b, "A4");
    assert_eq!((sda.digital, sda.i2c), (18, Some(I2cFunction::Sda)));
    let scl = pin(&b, "A5");
    assert_eq!((scl.digital, scl.i2c), (19, Some(I2cFunction::Scl)));
}

#[test]
fn external_interrupts_on_d2_d3() {
    let b = load();
    assert_eq!(pin(&b, "D2").ext_interrupt, Some(0));
    assert_eq!(pin(&b, "D3").ext_interrupt, Some(1));
    assert_eq!(
        b.pins.iter().filter(|p| p.ext_interrupt.is_some()).count(),
        2
    );
}

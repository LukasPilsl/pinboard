use pinboard_core::board::{Board, I2cFunction, Pin, PwmChannel, SpiFunction, UartRole};

fn load() -> Board {
    let path = format!(
        "{}/../boards/mega2560/board.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    Board::load(path).unwrap()
}

fn pin<'a>(b: &'a Board, name: &str) -> &'a Pin {
    b.pins
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no pin {name}"))
}

#[test]
fn counts_and_clock() {
    let b = load();
    assert_eq!(b.digital_pins, 54);
    assert_eq!(b.analog_pins, 16);
    assert_eq!(b.pins.len(), 70);
    assert_eq!(b.uarts, Some(4));
    assert_eq!(b.clock_hz, Some(16_000_000));
    assert!(!b.is_unverified("pins"));
}

#[test]
fn analog_pins_follow_digital_54_to_69() {
    let b = load();
    for n in 0..16u8 {
        let p = pin(&b, &format!("A{n}"));
        assert_eq!(p.digital, 54 + u32::from(n));
        assert_eq!(p.analog, Some(n));
    }
}

#[test]
fn fifteen_pwm_pins_with_timers() {
    let b = load();
    let mut got: Vec<(String, u8, PwmChannel)> = b
        .pins
        .iter()
        .filter_map(|p| p.pwm.as_ref().map(|w| (p.name.clone(), w.timer, w.channel)))
        .collect();
    got.sort_by_key(|(name, _, _)| name[1..].parse::<u32>().unwrap());
    let want = [
        ("D2", 3, PwmChannel::B),
        ("D3", 3, PwmChannel::C),
        ("D4", 0, PwmChannel::B),
        ("D5", 3, PwmChannel::A),
        ("D6", 4, PwmChannel::A),
        ("D7", 4, PwmChannel::B),
        ("D8", 4, PwmChannel::C),
        ("D9", 2, PwmChannel::B),
        ("D10", 2, PwmChannel::A),
        ("D11", 1, PwmChannel::A),
        ("D12", 1, PwmChannel::B),
        ("D13", 0, PwmChannel::A),
        ("D44", 5, PwmChannel::C),
        ("D45", 5, PwmChannel::B),
        ("D46", 5, PwmChannel::A),
    ];
    assert_eq!(got.len(), 15);
    for (g, (name, timer, channel)) in got.iter().zip(want.iter()) {
        assert_eq!(g.0, *name);
        assert_eq!(g.1, *timer, "timer of {name}");
        assert_eq!(g.2, *channel, "channel of {name}");
    }
    assert!(pin(&b, "D0").pwm.is_none());
    assert!(pin(&b, "D1").pwm.is_none());
}

#[test]
fn memory_sizes() {
    let b = load();
    let m = b.memory.as_ref().expect("memory table");
    assert_eq!(m.flash_bytes, Some(262_144));
    assert_eq!(m.sram_bytes, Some(8192));
    assert_eq!(m.eeprom_bytes, Some(4096));
}

#[test]
fn uart_pins() {
    let b = load();
    let uart = |name: &str| pin(&b, name).uart.as_ref().map(|u| (u.n, u.role));
    assert_eq!(uart("D0"), Some((0, UartRole::Rx)));
    assert_eq!(uart("D1"), Some((0, UartRole::Tx)));
    assert_eq!(uart("D19"), Some((1, UartRole::Rx)));
    assert_eq!(uart("D18"), Some((1, UartRole::Tx)));
    assert_eq!(uart("D17"), Some((2, UartRole::Rx)));
    assert_eq!(uart("D16"), Some((2, UartRole::Tx)));
    assert_eq!(uart("D15"), Some((3, UartRole::Rx)));
    assert_eq!(uart("D14"), Some((3, UartRole::Tx)));
    let with_uart = b.pins.iter().filter(|p| p.uart.is_some()).count();
    assert_eq!(with_uart, 8);
}

#[test]
fn d13_is_port_b_bit_7() {
    let b = load();
    let d13 = pin(&b, "D13");
    assert_eq!(d13.port, "B");
    assert_eq!(d13.bit, 7);
}

#[test]
fn spi_pins() {
    let b = load();
    let spi = |name: &str| pin(&b, name).spi;
    assert_eq!(spi("D50"), Some(SpiFunction::Miso));
    assert_eq!(spi("D51"), Some(SpiFunction::Mosi));
    assert_eq!(spi("D52"), Some(SpiFunction::Sck));
    assert_eq!(spi("D53"), Some(SpiFunction::Ss));
}

#[test]
fn i2c_pins() {
    let b = load();
    assert_eq!(pin(&b, "D20").i2c, Some(I2cFunction::Sda));
    assert_eq!(pin(&b, "D21").i2c, Some(I2cFunction::Scl));
}

#[test]
fn external_interrupt_pins() {
    let b = load();
    let mut got: Vec<(String, u8)> = b
        .pins
        .iter()
        .filter_map(|p| p.ext_interrupt.map(|n| (p.name.clone(), n)))
        .collect();
    got.sort();
    let want: Vec<(String, u8)> = [
        ("D18", 3),
        ("D19", 2),
        ("D2", 4),
        ("D20", 1),
        ("D21", 0),
        ("D3", 5),
    ]
    .iter()
    .map(|(n, i)| (n.to_string(), *i))
    .collect();
    assert_eq!(got, want);
}

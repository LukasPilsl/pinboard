//! USART (asynchronous mode): UCSRnA/B/C, UBRRn, UDRn, double-buffered transmitter,
//! 2-deep receive FIFO, 5-9 bit frames, parity and 1-2 stop bits.
//!
//! Timing is in CPU cycles. One bit lasts `(UBRR+1)*16` cycles (`*8` with U2X). A frame is
//! start + data bits + optional parity + 1 or 2 stop bits. A byte written to UDR is moved to the
//! shift register at the start of the next `tick`; UDRE is set again from then on. TXC is set
//! when the frame is fully shifted out and UDR is empty.
//!
//! Interrupts are level-style: RXC (flag and RXCIE), UDRE (flag and UDRIE) and TXC (flag and
//! TXCIE) are re-evaluated after every tick, write and acknowledge. Only TXC is cleared by the
//! acknowledge. Synchronous and SPI modes are not modelled (treated as asynchronous).

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::{regmap_atmega2560 as m2560, regmap_atmega328p as m328};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::rc::Rc;

const RXC: u8 = 1 << 7;
const TXC: u8 = 1 << 6;
const UDRE: u8 = 1 << 5;
const FE: u8 = 1 << 4;
const DOR: u8 = 1 << 3;
const UPE: u8 = 1 << 2;
const U2X: u8 = 1 << 1;
const MPCM: u8 = 1;
const RXCIE: u8 = 1 << 7;
const TXCIE: u8 = 1 << 6;
const UDRIE: u8 = 1 << 5;
const RXEN: u8 = 1 << 4;
const TXEN: u8 = 1 << 3;
const UCSZ2: u8 = 1 << 2;
const RXB8: u8 = 1 << 1;
const TXB8: u8 = 1;

/// Which chip the USART belongs to (selects addresses and vectors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsartVariant {
    Atmega328p,
    Atmega2560,
}

/// A frame the transmitter finished: data (up to 9 bits) and the CPU cycle it completed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxFrame {
    pub data: u16,
    pub cycle: u64,
}

#[derive(Debug, Default)]
struct HostState {
    tx: Vec<TxFrame>,
    tx_total: u64,
    rx: VecDeque<u8>,
}

/// Shareable host side of a USART: collect transmitted bytes, feed received bytes.
#[derive(Debug, Clone, Default)]
pub struct UsartHandle(Rc<RefCell<HostState>>);

impl UsartHandle {
    /// Bytes (low 8 bits of each frame) completed since the last call.
    pub fn take_tx(&self) -> Vec<u8> {
        self.take_tx_frames().iter().map(|f| f.data as u8).collect()
    }
    /// Completed frames with the cycle timestamp of their last stop bit.
    pub fn take_tx_frames(&self) -> Vec<TxFrame> {
        std::mem::take(&mut self.0.borrow_mut().tx)
    }
    /// Queue bytes for the receiver; each arrives after one frame time.
    pub fn push_rx(&self, bytes: &[u8]) {
        self.0.borrow_mut().rx.extend(bytes.iter().copied());
    }
    /// Total frames ever transmitted.
    pub fn tx_frames_total(&self) -> u64 {
        self.0.borrow().tx_total
    }
}

pub struct Usart {
    /// State touched since the last full tick (idle fast path).
    dirty: bool,
    /// Interrupt-controller version after the last full tick.
    last_irq: u64,
    addrs: [RangeInclusive<u16>; 1],
    base: u16,
    vec_rx: u8,
    vec_udre: u8,
    vec_tx: u8,
    host: UsartHandle,
    now: u64,
    ucsra: u8, // stored bits: TXC, FE, DOR, UPE, U2X, MPCM
    ucsrb: u8,
    ucsrc: u8,
    ubrr: u16,
    udr_tx: Option<u16>,
    shift: u16,
    tx_rem: Option<u64>,
    rx_fifo: VecDeque<u16>,
    rx_rem: Option<u64>,
    rx_shift: u16,
}

impl Usart {
    /// `index` is clamped to the chip (328P: 0, 2560: 0..=3).
    pub fn new(index: u8, variant: UsartVariant) -> Self {
        Self::new_with_handle(index, variant).0
    }

    pub fn new_with_handle(index: u8, variant: UsartVariant) -> (Self, UsartHandle) {
        let (base, rx, udre, tx) = match variant {
            UsartVariant::Atmega328p => (
                m328::UCSR0A,
                m328::VEC_USART_RX,
                m328::VEC_USART_UDRE,
                m328::VEC_USART_TX,
            ),
            UsartVariant::Atmega2560 => match index {
                0 => (
                    m2560::UCSR0A,
                    m2560::VEC_USART0_RX,
                    m2560::VEC_USART0_UDRE,
                    m2560::VEC_USART0_TX,
                ),
                1 => (
                    m2560::UCSR1A,
                    m2560::VEC_USART1_RX,
                    m2560::VEC_USART1_UDRE,
                    m2560::VEC_USART1_TX,
                ),
                2 => (
                    m2560::UCSR2A,
                    m2560::VEC_USART2_RX,
                    m2560::VEC_USART2_UDRE,
                    m2560::VEC_USART2_TX,
                ),
                _ => (
                    m2560::UCSR3A,
                    m2560::VEC_USART3_RX,
                    m2560::VEC_USART3_UDRE,
                    m2560::VEC_USART3_TX,
                ),
            },
        };
        let host = UsartHandle::default();
        let u = Usart {
            addrs: [base..=base + 6],
            base,
            vec_rx: rx,
            vec_udre: udre,
            vec_tx: tx,
            host: host.clone(),
            now: 0,
            ucsra: 0,
            ucsrb: 0,
            ucsrc: 0x06,
            ubrr: 0,
            udr_tx: None,
            shift: 0,
            tx_rem: None,
            rx_fifo: VecDeque::new(),
            rx_rem: None,
            dirty: true,
            last_irq: 0,
            rx_shift: 0,
        };
        (u, host)
    }

    pub fn handle(&self) -> UsartHandle {
        self.host.clone()
    }

    fn data_bits(&self) -> u64 {
        match ((self.ucsrc >> 1) & 3) | (self.ucsrb & UCSZ2) {
            0 => 5,
            1 => 6,
            2 => 7,
            7 => 9,
            _ => 8,
        }
    }
    fn frame_bits(&self) -> u64 {
        let parity = u64::from(self.ucsrc & 0x20 != 0);
        let stop = if self.ucsrc & 0x08 != 0 { 2 } else { 1 };
        1 + self.data_bits() + parity + stop
    }
    /// Cycles one frame takes at the current baud setting.
    pub fn frame_cycles(&self) -> u64 {
        let mul = if self.ucsra & U2X != 0 { 8 } else { 16 };
        (u64::from(self.ubrr) + 1) * mul * self.frame_bits()
    }
    fn mask(&self) -> u16 {
        ((1u32 << self.data_bits()) - 1) as u16
    }

    fn sync_irq(&self, ctx: &mut Ctx) {
        let set = |ctx: &mut Ctx, v: u8, on: bool| {
            if on {
                ctx.irq.raise(v);
            } else {
                ctx.irq.clear(v);
            }
        };
        set(
            ctx,
            self.vec_rx,
            !self.rx_fifo.is_empty() && self.ucsrb & RXCIE != 0,
        );
        set(
            ctx,
            self.vec_udre,
            self.udr_tx.is_none() && self.ucsrb & UDRIE != 0,
        );
        set(
            ctx,
            self.vec_tx,
            self.ucsra & TXC != 0 && self.ucsrb & TXCIE != 0,
        );
    }

    fn finish_rx(&mut self) {
        if self.rx_fifo.len() < 2 {
            self.rx_fifo.push_back(self.rx_shift);
        } else {
            self.ucsra |= DOR;
        }
    }
}

impl Peripheral for Usart {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }

    fn read(&mut self, addr: u16, stored: u8, ctx: &mut Ctx) -> u8 {
        match addr.wrapping_sub(self.base) {
            0 => {
                let mut v = self.ucsra & (TXC | FE | DOR | UPE | U2X | MPCM);
                if !self.rx_fifo.is_empty() {
                    v |= RXC;
                }
                if self.udr_tx.is_none() {
                    v |= UDRE;
                }
                v
            }
            1 => {
                let b8 = self.rx_fifo.front().is_some_and(|f| f & 0x100 != 0);
                (self.ucsrb & !RXB8) | if b8 { RXB8 } else { 0 }
            }
            2 => self.ucsrc,
            4 => self.ubrr as u8,
            5 => (self.ubrr >> 8) as u8,
            6 => {
                // Reading pops the FIFO; the error flags belong to the frame read.
                self.dirty = true;
                let v = self.rx_fifo.pop_front().unwrap_or(0);
                self.ucsra &= !(FE | DOR | UPE);
                self.sync_irq(ctx);
                v as u8
            }
            _ => stored,
        }
    }

    fn write(&mut self, addr: u16, value: u8, stored: u8, ctx: &mut Ctx) -> u8 {
        self.dirty = true;
        let mut ret = value;
        match addr.wrapping_sub(self.base) {
            0 => {
                if value & TXC != 0 {
                    self.ucsra &= !TXC;
                }
                self.ucsra = (self.ucsra & !(U2X | MPCM)) | (value & (U2X | MPCM));
                ret = self.ucsra;
            }
            1 => {
                self.ucsrb = value & !RXB8;
                if value & RXEN == 0 {
                    self.rx_fifo.clear();
                    self.rx_rem = None;
                }
            }
            2 => self.ucsrc = value,
            4 => self.ubrr = (self.ubrr & 0xFF00) | u16::from(value),
            5 => self.ubrr = (self.ubrr & 0x00FF) | (u16::from(value & 0x0F) << 8),
            6 => {
                if self.ucsrb & TXEN != 0 && self.udr_tx.is_none() {
                    let b8 = if self.ucsrb & TXB8 != 0 { 0x100 } else { 0 };
                    self.udr_tx = Some((u16::from(value) | b8) & self.mask());
                }
                ret = stored;
            }
            _ => {}
        }
        self.sync_irq(ctx);
        ret
    }

    fn cycles_until_event(&self, irq: &IrqController, _pins: &PinBus) -> u64 {
        // Same idle condition as the fast path in `tick`.
        if !self.dirty
            && irq.version() == self.last_irq
            && self.rx_rem.is_none()
            && (self.ucsrb & RXEN == 0 || self.host.0.borrow().rx.is_empty())
        {
            match self.tx_rem {
                None if self.udr_tx.is_none() => return u64::MAX,
                Some(rem) => return rem,
                _ => {}
            }
        }
        0
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        // Idle fast paths (registers, FIFO and interrupt lines unchanged since the last full
        // tick): nothing to do except advance time, or count down a transmission that does
        // not finish within `cycles`.
        if !self.dirty
            && ctx.irq.version() == self.last_irq
            && self.rx_rem.is_none()
            && (self.ucsrb & RXEN == 0 || self.host.0.borrow().rx.is_empty())
        {
            match self.tx_rem {
                None if self.udr_tx.is_none() => {
                    self.now += u64::from(cycles);
                    return;
                }
                Some(rem) if rem > u64::from(cycles) => {
                    self.tx_rem = Some(rem - u64::from(cycles));
                    self.now += u64::from(cycles);
                    return;
                }
                _ => {}
            }
        }
        let total = u64::from(cycles);
        // Transmitter.
        let mut used = 0u64;
        loop {
            if self.tx_rem.is_none() {
                match self.udr_tx.take() {
                    Some(d) => {
                        self.shift = d;
                        self.tx_rem = Some(self.frame_cycles());
                    }
                    None => break,
                }
            }
            let rem = self.tx_rem.unwrap_or(0);
            if rem <= total - used {
                used += rem;
                self.tx_rem = None;
                let mut h = self.host.0.borrow_mut();
                h.tx.push(TxFrame {
                    data: self.shift,
                    cycle: self.now + used,
                });
                h.tx_total += 1;
                drop(h);
                if self.udr_tx.is_none() {
                    self.ucsra |= TXC;
                }
            } else {
                self.tx_rem = Some(rem - (total - used));
                break;
            }
        }
        // Receiver.
        let mut left = total;
        if self.ucsrb & RXEN != 0 {
            loop {
                if self.rx_rem.is_none() {
                    let next = self.host.0.borrow_mut().rx.pop_front();
                    match next {
                        Some(b) => {
                            self.rx_rem = Some(self.frame_cycles());
                            self.rx_shift = u16::from(b) & self.mask();
                        }
                        None => break,
                    }
                }
                let rem = self.rx_rem.unwrap_or(0);
                if rem <= left {
                    left -= rem;
                    self.rx_rem = None;
                    self.finish_rx();
                } else {
                    self.rx_rem = Some(rem - left);
                    break;
                }
            }
        }
        self.now += total;
        self.sync_irq(ctx);
        self.dirty = false;
        self.last_irq = ctx.irq.version();
    }

    fn on_irq_ack(&mut self, vector: u8, ctx: &mut Ctx) {
        self.dirty = true;
        if vector == self.vec_tx {
            self.ucsra &= !TXC;
        }
        self.sync_irq(ctx);
    }

    fn reset(&mut self) {
        self.dirty = true;
        self.now = 0;
        self.ucsra = 0;
        self.ucsrb = 0;
        self.ucsrc = 0x06;
        self.ubrr = 0;
        self.udr_tx = None;
        self.tx_rem = None;
        self.rx_fifo.clear();
        self.rx_rem = None;
        let mut h = self.host.0.borrow_mut();
        h.rx.clear();
        h.tx.clear();
    }
}

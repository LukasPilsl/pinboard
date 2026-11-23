// Phase 1 blink for the Pinboard CPU core.
// No Timer0, no Serial, no delay()/millis(): the emulator has no peripherals yet.
// The LED is toggled with the PINB toggle trick, one half period of 1 ms per loop.
#include <avr/io.h>
#include <util/delay.h>

#if defined(__AVR_ATmega2560__)
#define LED_BIT _BV(7)  // D13 = PB7 on the Mega 2560
#else
#define LED_BIT _BV(5)  // D13 = PB5 on the Uno (ATmega328P)
#endif

void setup() {
  DDRB |= LED_BIT;
}

void loop() {
  PINB = LED_BIT;
  _delay_ms(1);
}

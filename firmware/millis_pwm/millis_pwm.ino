// Phase 2 e2e: analogWrite on two timers plus millis() printed every 100 ms.
void setup() {
  Serial.begin(9600);
#if defined(__AVR_ATmega2560__)
  analogWrite(5, 128);  // OC3A (Timer3)
  analogWrite(6, 64);   // OC4A (Timer4)
#else
  analogWrite(9, 64);   // OC1A (Timer1)
  analogWrite(5, 128);  // OC0B (Timer0)
#endif
}

void loop() {
  static unsigned long next = 100;
  while (millis() < next) {
  }
  Serial.println(millis());
  next += 100;
}

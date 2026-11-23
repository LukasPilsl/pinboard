// Phase 2 e2e: Serial.println over USART0 at 9600 baud.
void setup() {
  Serial.begin(9600);
}

void loop() {
  Serial.println("Hello 42");
  delay(100);
}

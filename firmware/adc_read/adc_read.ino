// Phase 2 e2e: analogRead(A0) printed every 50 ms. The host sets the A0 voltage.
void setup() {
  Serial.begin(9600);
}

void loop() {
  Serial.println(analogRead(A0));
  delay(50);
}

// Echoes every received byte back on Serial (the Serial Monitor round-trip check).
void setup() {
  Serial.begin(9600);
}

void loop() {
  while (Serial.available() > 0) {
    char c = Serial.read();
    Serial.write(c);
  }
}

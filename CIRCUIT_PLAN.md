# Implementierungsplan: PCF8584-Sequenzer

Dieser Plan beschreibt den schrittweisen Aufbau der in `CIRCUIT.md` definierten Zustandsmaschine. Die Schaltung wird in handhabbaren, funktionell testbaren Phasen in `src/circuits.rs` implementiert. So stellen wir sicher, dass Timing-Ketten und Logikpfade sauber ineinandergreifen, bevor die Komplexität zu groß wird.

---

## Phase 1: Infrastruktur und Start-Frontend
**Ziel:** Das asynchrone Eingangsmodul fängt Trigger ab und formt einen sauberen internen Start- und Reset-Puls für die Maschine.

*   **Schritte:**
    1. Definition aller benötigten `NET_...`-Konstanten in `circuits.rs`.
    2. Aufbau der ODER-Verknüpfung für `Init` und `V_Out`.
    3. Aufbau des Flankendetektors (Puls-Former): Ursprungssignal parallel durch 3 Inverter, dann beides in ein AND-Gatter (`start_pulse`).
    4. Einbau von `HC74_1` (Start-/Freigabelatch).
    5. Invertierung des `start_pulse` und Anschluss an `HC74_1.PRE_N`.
*   **Meilenstein-Test:** Ein kurzes Signal an `Init` oder `V_Out` muss einen einmaligen, sauberen Puls an `start_pulse` erzeugen und `HC74_1.Q` (`enable_ff_q`) dauerhaft auf HIGH setzen.

## Phase 2: Synchronisation und Sequenzer (HC4017)
**Ziel:** Die asynchrone Freigabe wird in die Takt-Domäne überführt und der 4-Phasen-Taktgeber (HC4017) beginnt zyklisch zu laufen.

*   **Schritte:**
    1. Einbau von `HC74_2` als Synchronisierer (`enable_ff_q` an `D`, System-`CLK` an `CLK`).
    2. Ausgang `HC74_2.Q` (`sync_enable`) wird mit dem Freigabe-Pfad `and_inc` (zunächst nur AND mit System-Takt) verknüpft.
    3. Einbau des `HC4017`. Clock-Eingang kommt aus `and_inc`.
    4. Reset-Pfad des `HC4017` aufbauen: OR-Gatter aus `start_pulse` und `CQ3` (Phase 4).
*   **Meilenstein-Test:** Nach dem Startsignal beginnt der HC4017 mit Systemtakt von Q0 bis Q3 zu zählen und startet nach Q3 (durch Eigen-Reset) wieder bei Q0.

## Phase 3: Ablaufsteuerung und Zähler (HC393)
**Ziel:** Die Maschine kontrolliert das Fortschreiten des Sequenzers basierend auf externen Bedingungen und zählt die Adressen hoch.

*   **Schritte:**
    1. `WR_AND` aus `CQ0` und `sync_enable` erzeugen.
    2. `PIN_OK`-Logik aufbauen: NAND aus `PCF_PIN` und `BIT9`, AND-verknüpft mit `CQ1` (`PIN_OK_AND`).
    3. `INC_OK` aufbauen (OR-Gatter, das `WR_AND`, `PIN_OK` und `CQ2` bündelt) und als Taktfreigabe an `and_inc` zurückführen.
    4. Einbau des `HC393` Adresszählers. Reset kommt von `start_pulse`.
    5. Einbau des Inverters zwischen `CQ2` und `HC393.CLK`, damit der Zähler wie gewünscht mit der fallenden Flanke am Ende von Phase 2 schaltet.
*   **Meilenstein-Test:** Der HC4017 pausiert in Phase 1 (`CQ1`), bis das (simulierte) `PIN`-Signal LOW geht. In Phase 2 (`CQ2`) erhöht sich der Zählerstand des HC393 zuverlässig.

## Phase 4: Speicher, Adress-/Datenpfad und Multiplexer
**Ziel:** Die aktuelle Adresse fördert das korrekte Datenwort aus ROM oder RAM zutage und der Datenbus liegt an den Ausgängen an.

*   **Schritte:**
    1. Einbau von `At28c256` (ROM) und `Hm62256` (RAM). Zuweisung der statischen Speicherarrays.
    2. Verbindung der `HC393.Q`-Ausgänge mit den Adress-Pins beider Speicher.
    3. Einbau der vier `HC157` Multiplexer (da je Chip 4 Bit gemuxt werden, wir aber für 16 Bit Daten 4 Instanzen brauchen) oder Nutzung einer 16-Bit Variante, falls im Simulator vorhanden. (Anmerkung: Aktuell ist HC157 ein 4-Bit-Mux. Wir müssen ggf. 4 Instanzen instanziieren, da ein 16-Bit-Wort anliegt, von dem die relevanten Daten Bits D0-D7 gemuxt werden müssen. Bit 8, 9, 15 müssen ebenfalls ggf. gemuxt werden - abhängig davon, ob RAM und ROM unterschiedliche Steuer-Bits haben).
    4. Trennung des 16-Bit-Busses in logische Einzelsignale (D0-D7, Bit 8 = A0, Bit 9 = PIN_COND, Bit 15 = LAST_BYTE).
*   **Meilenstein-Test:** Jeder HC393-Zählschritt ändert sauber die Daten an den internen Netzen für D0-D7, A0, PIN_COND und LAST_BYTE, abhängig vom Status des `Init`-Pins (Mux selection).

## Phase 5: Abschluss und Abschaltlogik
**Ziel:** Die Maschine erkennt das Ende der Befehlskette und kappt selbstständig ihre Freigabe.

*   **Schritte:**
    1. Einbau des `STOP_NAND`-Gatters: Eingang 1 ist `WR_AND`, Eingang 2 ist `BIT15` (aus dem Mux-Datenpfad).
    2. Verbindung des `STOP_NAND`-Ausgangs mit `HC74_1.CLR_N` (ersetzt den bisherigen Dummystatus).
    3. Erzeugung des `PCF_WR_N`-Signals: Invertierung von `WR_AND`.
    4. Erzeugung des `PCF_RESET_N`-Signals: Invertierung von `start_pulse`.
*   **Meilenstein-Test:** Die Maschine spult einen Speicherblock ab. Sobald bei einem Wort Bit 15 HIGH ist, triggert der Schreibvorgang (`WR_AND`) den Latch-Reset. Die Maschine friert ein (Takt auf HC4017 gestoppt), alle relevanten Ausgänge gehen auf Ruhepegel.

## Phase 6: Board-Integration (Bridge)
**Ziel:** Die simulierten Pins steuern echte GPIOs am Pico und reagieren auf echte Peripherie.

*   **Schritte:**
    1. Mapping der `NET_...`-Konstanten auf die `BoardOutputs` (D0-D7, A0, WR/CS, Reset) und `BoardInputs` (Init, V_Out, PIN5).
    2. Erweiterung der `board_input_task` / `simulator_task` in `board.rs`, um die echten Hardware-Zustände aus dem Simulator in die Realität durchzureichen.
*   **Meilenstein-Test:** Gesamtsystem-Test mit Oszilloskop / Logikanalysator auf der Ziel-Hardware.

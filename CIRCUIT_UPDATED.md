# Finale Hardware-Architektur: PCF8584 Zustandsmaschine

**Ziel:** Die Schaltung ist eine hardwareähnliche Zustandsmaschine, die nach einem Startsignal (`Init` oder `V_Out`) eine Byte-Sequenz aus ROM oder RAM über den PCF8584 via I²C an die VK16K33-Displays ausgibt. Dabei wartet sie hardware-gesteuert auf das Ready-Signal des I²C-Controllers und schaltet sich bei Ablauf der Sequenz selbst ab.

---

## Bauteile & Logikblöcke

*   **HC74_1:** Start-/Freigabelatch der Schaltung.
*   **HC74_2:** Synchronisiert die asynchrone Freigabe mit der fallenden Flanke der System-CLK.
*   **HC74_3:** Source-Latch (Mux-Select). Merkt sich beim Start-Puls, ob `Init` (ROM) oder `V_Out` (RAM) gedrückt wurde.
*   **HC4017:** Sequencer mit den Phasen: Schreiben (`CQ0`), Warten auf PCF (`CQ1`), Adresse inkrementieren (`CQ2`), Selbst-Reset (`CQ3`).
*   **HC393 (Bank 1 & 2):** 8-Bit Adresszähler. Bank 1 liefert `A0` bis `A3` (die 16 Wörter pro Loop). Bank 2 kaskadiert als Blockzähler.
*   **[SIMULATION ONLY] HC393 (Bank 3):** Frame-Rotator für das RAM. Zählt bei jedem durchgelaufenen Bild (Disable-Flanke) einen Block weiter.
*   **HC157 (x4):** 16-Bit Multiplexer. Wählt anhand des HC74_3 (Mux-Select), ob ROM- oder RAM-Daten auf den PCF-Bus gelegt werden.
*   **[SIMULATION ONLY] HC157 (x1):** 4-Bit Mux für die Adressleitungen `A4` bis `A7` (schaltet in der Simulation zwischen dem ROM-Hardwarezähler und dem RAM-Auto-Rotator um).

---

## PCF8584 Spezialbeschaltung (Die "Steckbrett-Survival-Rules")

*   **/WR und /CS verbunden:** Der Schreibpuls treibt `/WR` und `/CS` **simultan**. Dadurch validiert der Chip das Ende jedes Schreibzugriffs garantiert (kein Festfrieren und keine Geister-Reads durch dauerhaftes GND auf CS).
*   **/RD hart auf VCC:** Verhindert zwingend, dass Rauschen auf der Lese-Leitung den PCF dazu bringt, die Datenleitungen als Ausgang zu treiben (Kurzschluss-Gefahr!).
*   **Hardware-POR an /RESET:** Auf der Platine muss der `/RESET`-Pin des PCF über ein RC-Glied (Widerstand+Kondensator) verzögert werden, damit der Chip erst bootet, wenn der 8-MHz-Taktgeber stabil schwingt. *(Im Simulator lösen wir das durch eine Software-Pause in board.rs).*
*   **Das ENI-Bit (Enable Interrupt):** Die Konfigurationsbytes im ROM müssen bei `S1` zwingend das Bit 3 (`ENI`) auf `1` setzen (z. B. `0xCD` statt `0xC5`), sonst zieht der PCF seinen `PIN` am Ende der Kommunikation nie auf LOW und die Zustandsmaschine friert ein.
*   **Abblockkondensatoren:** Zwingend 100 nF Keramik ganz nah an den VCC/GND-Pins des 8-MHz-Oszillators und des PCF8584 platzieren, um Spannungseinbrüche und 1-ms-Rauschen zu killen.

---

## Signalkette & Frontend

1.  **Entprellung [Hardware-TBD]:** Echte Taster an `Init` und `V_Out` müssen physisch entprellt werden.
2.  `Init` und `V_Out` werden **ODER**-verknüpft.
3.  Dieses kombinierte Startsignal geht direkt sowie über **3 in Reihe geschaltete Inverter** verzögert in ein **AND**-Gatter. Das formt exakt bei jedem Tastendruck einen perfekten 45-ns-Impuls (`start_pulse`).
4.  `start_pulse` geht über einen weiteren Inverter an `HC74_1.PRE_N` (Setzt die Maschine asynchron auf aktiv).
5.  `start_pulse` geht auf `HC393.RESET` (setzt die Adresszähler Bank 1 und 2 auf Null).
6.  Ein weiterer Pfad erzwingt den Sequenzer-Reset (`HC4017.MR`) als **OR** aus `start_pulse` und Phase 4 (`CQ3`).
7.  **Der Quellen-Merker (`HC74_3`):** Der `D`-Eingang liegt an `Init`. Der `CLK`-Eingang liegt am kombinierten Start-Signal (`OR` aus Init/V_Out). Beim Drücken latcht er das Signal dauerhaft durch -> geht auf die `SELECT`-Pins der `HC157` Multiplexer.

---

## Ablaufsteuerung & Takt (Anti-Glitch-Design)

1.  `HC74_1.Q` (`enable_ff_q`) geht auf `HC74_2.D`.
2.  Die System-`CLK` wird **invertiert** und geht auf `HC74_2.CLK`. Dadurch synchronisiert sich das Freigabesignal (`sync_enable`) absolut sicher auf der *fallenden* Taktflanke!
3.  Der System-Takt (`CLK`) geht **direkt** an den Clock-Pin des `HC4017`. Kein Zerstückeln des Takts!
4.  Die Taktfreigabe passiert über den Active-LOW-Pin `HC4017.CKEN`. Dieser wird von einem **NAND** aus `sync_enable` und `INC_OK` gesteuert.

---

## Phasen des HC4017 (Der Zyklus)

*   **Q0 (Schreiben):** `CQ0` und `sync_enable` bilden das Signal `WR_AND`. Invertiert ergibt das direkt unseren `/WR` (und `/CS`) Impuls für den PCF8584. `WR_AND` zieht passiv auch `INC_OK` hoch, damit der Sequenzer weiterdreht.
*   **Q1 (Wait on PCF):** `CQ1` wird mit dem Status des PCF-Ready-Pins ODER-verknüpft. Wir nutzen dafür `PIN_NAND_OUT = NAND(PCF_PIN, BIT9)`. Ein AND aus CQ1 und PIN_NAND_OUT erlaubt das Weiterschalten (`INC_OK`) in Phase 1 nur, wenn der PCF fertig ist oder gar nicht erst gewartet werden muss.
*   **Q2 (Inkrement):** Gibt den Takt frei (`CQ2` treibt direkt `INC_OK`). Gleichzeitig wird `CQ2` **invertiert** und fungiert als Clock für den `HC393`-Adresszähler. So zählt die Adresse sicher auf der fallenden Flanke nach Phase 2 hoch.
*   **Q3 (Reset):** Resettet den HC4017 kompromisslos über MR und wirft ihn auf Q0 zurück.

---

## Datenpfad & MUX

1.  Der `HC393` liefert die Adresse `A0` bis `A7` (bzw. in der Simulation für A4-A7 den Frame-Zähler).
2.  ROM und RAM füttern permanent ihre ausgewählten Daten auf den Bus.
3.  Die `HC157`-Batterie wählt aus RAM oder ROM.
4.  Bits 0..7: Echte Daten.
5.  Bit 8: Steuert den `A0`-Pin des PCF8584 (Kommando vs. Daten).
6.  Bit 9: **Wait-Flag**. Wenn HIGH, greift die `CQ1`-Warteschleife.
7.  Bit 15: **Stop-Flag (EOR)**.

---

## Die Stop-Bedingung

1.  Wenn in Phase 0 (`WR_AND` ist HIGH) gelesen wird, dass `BIT15` ebenfalls HIGH ist, dann schlägt das **STOP_NAND**-Gatter zu.
2.  Der Ausgang zieht den Reset-Pin (`/CLR`) von `HC74_1` gnadenlos auf LOW.
3.  Die Maschine entzieht sich selbst die Freigabe und stoppt am Ende dieses Taktzyklus.
4.  *[SIMULATION ONLY]*: Die exakt hier generierte fallende Flanke von `ENABLE_FF_Q` nutzen wir im Simulator als Clock-Signal, um die RAM-Adresse auf das nächste "Laufschrift"-Bild rotieren zu lassen (`NET_FRAME_CLK = AND(ENABLE_FF_Q, HC74_3_QN)`).

---

## Netzliste (v2.0 - Finales Hardware/Simulator-Layout)

| Funktionaler Pfad | Gatter / Bauteil | Eingang / Formel | Ausgang (Netz) |
| :--- | :--- | :--- | :--- |
| **Frontend** | OR_Start | `Init` OR `V_Out` | `START_OR` |
| Frontend | Not_Kette | 3x Inverter aus `START_OR` | `START_INV_3` |
| Frontend | Pulse_AND | `START_OR` AND `START_INV_3` | **`START_PULSE`** |
| Latch-Sets | Pulse_Inverter | NOT(`START_PULSE`) | `PRE_N` (für HC74_1) |
| Source-Speicher | HC74_3 | D=`INIT`, CLK=`START_OR` | **`MUX_SELECT`** (=HC74_3.Q) |
| **Sync & Enable** | HC74_1 | PRE=`PRE_N`, CLR=`STOP_NAND` | **`ENABLE_FF_Q`** |
| Sync & Enable | Clk_Inverter | NOT(`CLK`) | `CLK_INV` |
| Sync & Enable | HC74_2 | D=`ENABLE_FF_Q`, CLK=`CLK_INV` | **`SYNC_ENABLE`** |
| **Sequenzer** | NAND_CKEN | NAND(`SYNC_ENABLE`, `INC_OK`) | `HC4017_CKEN` |
| Sequenzer | OR_Reset | OR(`START_PULSE`, `CQ3`) | `HC4017_MR` |
| Sequenzer | HC4017 | CLK=`CLK`, MR=`HC4017_MR`, EN=`CKEN`| `CQ0`, `CQ1`, `CQ2`, `CQ3` |
| **Write-Phase** | WR_AND_Gate | AND(`CQ0`, `SYNC_ENABLE`) | **`WR_AND`** |
| Write-Phase | PCF_WR_Inverter | NOT(`WR_AND`) | **`PCF_WR_N`** (geht an /WR & /CS) |
| Stop-Phase | STOP_NAND_Gate | NAND(`WR_AND`, `BIT15`) | **`STOP_NAND`** (resettet HC74_1) |
| **Wait-Logik** | PIN_NAND_Gate | NAND(`PCF_PIN`, `BIT9`) | `PIN_NAND_OUT` |
| Wait-Logik | PIN_OK_AND_Gate | AND(`CQ1`, `PIN_NAND_OUT`) | `PIN_OK_AND` |
| Weiterschalten | INC_OK_OR_1 | OR(`WR_AND`, `PIN_OK_AND`) | `INC_OK_PART` |
| Weiterschalten | INC_OK_OR_2 | OR(`INC_OK_PART`, `CQ2`) | **`INC_OK`** |
| **Adressierung**| Inc_Inverter | NOT(`CQ2`) | `HC393_CLK` |
| Adressierung | HC393 | CLK=`HC393_CLK`, MR=`START_PULSE` | `A0` bis `A7` (Adressbus) |
| **Multiplexing** | HC157 (x4) | SEL=`MUX_SELECT`, ROM/RAM_D | `MUX_Y[0..15]` (Bus an PCF) |

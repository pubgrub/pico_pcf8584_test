Ziel
Die Schaltung ist eine hardwareähnliche Zustandsmaschine, die nach einem Startsignal eine Byte-Sequenz aus ROM oder RAM über den PCF8584 ausgibt. Sie läuft solange, bis das letzte Byte markiert ist, und schaltet sich dann selbst ab.

Bauteile
HC74_1: Start-/Freigabelatch der Schaltung.

HC74_2: synchronisiert die Freigabe mit der System-CLK.

HC4017: Sequencer mit den Phasen Schreiben, Warten auf PIN, Adresse inkrementieren, Stop.

HC393: Adresszähler für ROM/RAM.

HC157: wählt ROM oder RAM als Datenquelle.

Gatter und Inverter: erzeugen Startimpuls, Schreibimpuls, Freigabe- und Resetlogik.

Eingangssignale
Init: startet die Initialisierung aus ROM.

V_Out: startet die Videoausgabe aus RAM.

PIN: Ready-Signal des PCF8584, aktiv LOW.

CLK: Systemtakt für HC74_2.

Signalkette
Init und V_Out werden ODER-verknüpft.

Dieses Startsignal geht direkt sowie über 3 in Reihe geschaltete Inverter verzögert/invertiert in ein AND-Gatter, um einen Impuls zu formen.

Der Impuls (start_pulse) geht über einen Inverter auf HC74_1.PRE_N und setzt den Latch asynchron.

Derselbe Startpfad (start_pulse) setzt den HC393 zurück.

Über einen Inverter wird der PCF8584-Reset angesteuert.

Ein weiterer Pfad setzt HC4017 zurück, abhängig von CQ3 und start_pulse.

Ablaufsteuerung
HC74_1.Q geht auf HC74_2.D.

HC74_2.CLK ist der Systemtakt.

HC74_2.Q aktiviert über ein 4-fach-AND das INC-Signal des HC4017.

HC4017.Q0 und HC74_2.Q bilden WR_AND.

WR_AND wird invertiert und steuert /WR des PCF8584.

WR_AND geht zusätzlich direkt auf INC_OK.

HC4017.Q1 prüft zusammen mit PIN_OK, ob der PCF bereit ist.

PIN_OK entsteht aus PIN und Bit 9 des aktuellen Datenworts.

HC4017.Q2 gibt den Schritt frei, inkrementiert den HC393 (über einen Inverter) und trägt ebenfalls zu INC_OK bei.

HC4017.Q3 resetet den HC4017.

Datenpfad
HC393 liefert die Adresse.

Adresse geht an ROM und RAM.

HC157 wählt je nach Init zwischen ROM und RAM.

Der Ausgang von HC157 geht zum PCF8584-Datenbus.

Bit 8 des Datenworts ist A0.

Bit 9 bedeutet „PIN muss LOW sein“.

Bit 15 bedeutet „letztes Byte“.

Stop-Bedingung
WR_AND und Bit 15 werden in ein NAND-Gatter geführt.

Dessen Ausgang resetet HC74_1 (CLR_N).

Dadurch schaltet sich die Maschine nach dem letzten Byte sauber ab.

Wichtig: Das letzte Byte wird noch geschrieben, bevor die Abschaltung greift.

Phasen des HC4017
Q0: Schreiben.

Q1: Warten auf PIN LOW.

Q2: Adresse inkrementieren, nächstes Byte vorbereiten.

Q3: Reset des Sequenzers.

Funktionsablauf
Startsignal kommt über Init oder V_Out.

Maschine wird freigegeben und zurückgesetzt.

ROM oder RAM wird über HC157 gewählt.

HC393 liefert die aktuelle Adresse.

HC4017 steuert das Schreibfenster.

Wenn PIN bereit ist, darf die Maschine weiter.

Bei Bit 15 wird nach dem Write abgeschaltet.


Hier ist die Netzliste v1.1 in einer kompakten, implementierbaren Form.

Start-Frontend
Init und V_Out gehen auf ein OR-Gatter.

Dessen Ausgang geht auf ein AND-Gatter und parallel durch 3 Inverter in Reihe auf den zweiten Eingang desselben AND-Gatters.

Der Ausgang dieses Flankendetektors ist start_pulse.

start_pulse geht über einen Inverter auf HC74_1.PRE_N.

start_pulse geht auf HC393.RESET.

start_pulse geht über einen Inverter auf PCF_RESET_N.

start_pulse geht zusammen mit CQ3 auf ein OR-Gatter für HC4017.RESET.

Freigabelogik
HC74_1.Q heißt enable_ff_q.

enable_ff_q geht auf HC74_2.D.

HC74_2.CLK ist CLK.

HC74_2.Q heißt sync_enable.

sync_enable geht auf ein 4-fach AND als and_inc.

and_inc erzeugt die Freigabe für den HC4017.INC-Pfad.

Sequencer
HC4017.Q0 heißt CQ0.

HC4017.Q1 heißt CQ1.

HC4017.Q2 heißt CQ2.

HC4017.Q3 heißt CQ3.

Schreibpfad
CQ0 und sync_enable gehen auf WR_AND.

WR_AND geht direkt auf INC_OK.

WR_AND geht über einen Inverter auf PCF_WR_N.

WR_AND geht zusammen mit BIT15 auf STOP_NAND.

STOP_NAND geht auf HC74_1.CLR_N.

PIN-Wartepfad
CQ1 geht auf PIN_OK_AND.

PCF_PIN und BIT9 gehen auf ein NAND.

Der NAND-Ausgang geht in PIN_OK_AND.

PIN_OK_AND geht auf INC_OK.

Inkrementpfad
CQ2 geht auf INC_OK.

CQ2 geht über einen Inverter auf HC393.CLK.

INC_OK geht auf and_inc.

Adress- und Datenpfad
HC393.Q[...] geht auf die Adressleitungen von ROM und RAM.

Init steuert HC157.SELECT.

HC157 wählt ROM bei Init = HIGH, RAM bei Init = LOW.

HC157.Y[...] geht auf den PCF8584-Datenbus.

Abschaltlogik
BIT15 bezeichnet das „letztes Byte“-Bit.

BIT15 und WR_AND gehen auf STOP_NAND.

STOP_NAND resetet HC74_1 über CLR_N.

Dadurch wird die Maschine nach dem letzten Write abgeschaltet.

Ergebnis pro Zyklus
Startimpuls setzt die Maschine.

HC74_2 synchronisiert die Freigabe.

HC4017 durchläuft Write, Wait, Increment, Stop.

HC393 liefert die Adresse.

HC157 wählt ROM oder RAM.

WR_AND erzeugt den PCF-Write.

BIT15 beendet die Maschine nach dem letzten Byte.


| Bauteil             | Pin / Signal   | Verbindung / Funktion                   |
| ------------------- | -------------- | --------------------------------------- |
| Init                | Eingang        | Startet ROM-Initialisierung.            |
| V_Out               | Eingang        | Startet RAM-/Videoausgabe.              |
| OR1                 | Eingang 1      | Init                                    |
| OR1                 | Eingang 2      | V_Out                                   |
| Start_Inv_1         | Eingang        | Ausgang OR1                             |
| Start_Inv_2         | Eingang        | Ausgang Start_Inv_1                     |
| Start_Inv_3         | Eingang        | Ausgang Start_Inv_2                     |
| Pulse_AND           | Eingang 1      | Ausgang OR1                             |
| Pulse_AND           | Eingang 2      | Ausgang Start_Inv_3                     |
| Pulse_AND           | Ausgang        | start_pulse                             |
| Pulse_Inverter      | Eingang        | start_pulse                             |
| HC74_1              | PRE_N          | Ausgang Pulse_Inverter                  |
| HC74_1              | CLR_N          | STOP_NAND                               |
| HC74_1.Q            | Ausgang        | enable_ff_q                             |
| HC74_2.D            | Eingang        | enable_ff_q                             |
| HC74_2.CLK          | Eingang        | CLK                                     |
| HC74_2.Q            | Ausgang        | sync_enable                             |
| AND-inc             | Eingang 1      | sync_enable                             |
| AND-inc             | Eingang 2      | Freigabepfad des HC4017                 |
| HC4017.CLK          | Eingang        | aus AND-inc bzw. freigegebenem Taktpfad |
| HC4017.Q0           | Ausgang        | CQ0                                     |
| HC4017.Q1           | Ausgang        | CQ1                                     |
| HC4017.Q2           | Ausgang        | CQ2                                     |
| HC4017.Q3           | Ausgang        | CQ3                                     |
| WR_AND              | Eingang 1      | CQ0                                     |
| WR_AND              | Eingang 2      | sync_enable                             |
| WR_AND              | Ausgang        | WR_AND                                  |
| Inverter            | Eingang        | WR_AND                                  |
| Inverter            | Ausgang        | PCF_WR_N                                |
| PIN_OK_AND          | Eingang 1      | CQ1                                     |
| NAND (PIN-Pfad)     | Eingang 1      | PCF_PIN                                 |
| NAND (PIN-Pfad)     | Eingang 2      | BIT9                                    |
| NAND (PIN-Pfad)     | Ausgang        | in PIN_OK_AND                           |
| PIN_OK_AND          | Ausgang        | PIN_OK                                  |
| INC_OK              | Eingang        | WR_AND                                  |
| INC_OK              | Eingang        | PIN_OK                                  |
| INC_OK              | Eingang        | CQ2                                     |
| INC_OK              | Ausgang        | Freigabe für and_inc                    |
| Inc_Inverter        | Eingang        | CQ2                                     |
| HC393.CLK / INC     | Eingang        | Ausgang Inc_Inverter                    |
| HC393.RESET         | Eingang        | start_pulse                             |
| HC393.Q[...]        | Ausgänge       | Adressbus zu ROM und RAM                |
| ROM                 | Adress-Eingang | HC393.Q[...]                            |
| RAM                 | Adress-Eingang | HC393.Q[...]                            |
| HC157.SELECT        | Eingang        | Init                                    |
| HC157.ENABLE_N      | Eingang        | fest aktiv bzw. passend zur Beschaltung |
| HC157.A[...]        | Eingänge       | ROM-Daten                               |
| HC157.B[...]        | Eingänge       | RAM-Daten                               |
| HC157.Y[...]        | Ausgänge       | PCF8584-Datenbus D0..D7                 |
| BIT8                | Signal         | A0 für den PCF8584                      |
| BIT9                | Signal         | Voraussetzung für PIN_OK                |
| BIT15               | Signal         | letztes Byte                            |
| STOP_NAND           | Eingang 1      | WR_AND                                  |
| STOP_NAND           | Eingang 2      | BIT15                                   |
| STOP_NAND           | Ausgang        | HC74_1.CLR_N                            |
| CQ3                 | Ausgang        | Resetpfad des HC4017                    |
| OR für HC4017.RESET | Eingang 1      | CQ3                                     |
| OR für HC4017.RESET | Eingang 2      | start_pulse                             |
| OR für HC4017.RESET | Ausgang        | HC4017.RESET                            |

# Bancs de validation PCAN

Deux bancs : le **banc A** (un PCAN-USB, réception seule, disponible et validé) et le **banc B** (recette M1, à exécuter quand le faisceau sera disponible).

Le pilote charge `PCANBasic.dll` depuis les répertoires système (PEAK l'installe dans `System32`), pas depuis le `PATH`.

## Banc A : PCAN-USB + appareil à 250 kbit/s

### Montage

```
  Appareil tiers (émet à 250 kbit/s) ──── bus CAN ──── PCAN-USB (pcan:usb1) ──── PC
```

- Un seul canal, **réception seule** : rien n'est émis sur ce bus (l'appareil est un nœud réel inconnu). Ni `--generate`, ni `BUSGENIUS_PCAN_TX`.
- Le PCAN-USB n'est **pas** en `--listen-only` : il doit acquitter les trames, sinon l'appareil part en erreur d'acquittement.

### Commandes (PowerShell)

```powershell
# Tests matériels mono-canal
$env:BUSGENIUS_PCAN_TESTS = "1"; $env:BUSGENIUS_PCAN_RX = "pcan:usb1"; $env:BUSGENIUS_PCAN_BITRATE = "250000"
cargo test -p busgenius-drivers --test pcan_hw -- --ignored --test-threads=1

# CLI
cargo build --release -p busgenius
target\release\busgenius.exe list
target\release\busgenius.exe record -o bancA.bglog --interface pcan:usb1 --bitrate 250000 --duration 600
target\release\busgenius.exe info bancA.bglog
```

### Résultats (2026-11-30)

| Élément | Valeur |
|---|---|
| API PCAN-Basic / `PCANBasic.dll` (System32) | 4.10.1.968 (« PCAN-Basic API Library, x64 », produit 4.10) |
| Pilote PEAK (PCAN-USB) | à renseigner (PCAN-View / panneau PEAK) |
| Firmware PCAN-USB | à renseigner |

**Tests matériels** : 10 réussis, 0 échec. 6 réellement exercés : `listen_only_still_receives`, `missing_channel_fails_clearly`, `open_close_reopen`, `receives_traffic_with_monotonic_hardware_timestamps`, `second_open_of_the_same_channel_fails_clearly`, `zero_timeout_returns_immediately`. 4 sautés par conception (comptés « ok ») : `listen_only_does_not_acknowledge`, `remote_frame_round_trip`, `round_trip_between_two_channels` (« BUSGENIUS_PCAN_TX not set », ils émettent) ; `timeout_is_respected_on_a_silent_bus` (« bus is not silent » : l'appareil émet en continu).

**`list`** :

```
virtual  built-in virtual bus
pcan:usb1  PCAN-USB  ch1  device 0x0000  classic  available
```

**`record`** (10 min, code de sortie 0 ; sortie de l'exécution **antérieure aux corrections** du 2026-11-30, ancien format de résumé) :

```
ch0: sent -, received 29519, written 29520, lost 0, overruns 0
Summary: 29520 frames written to bancA.bglog
```

L'écart `received 29519` / `written 29520` venait du résumé : les compteurs étaient lus avant l'arrêt de l'acquisition, la dernière trame (reçue entre les deux) était écrite sans être comptée. Corrigé : les compteurs sont lus après l'arrêt, et toute incohérence `received != written + lost` est maintenant signalée (`chX: count mismatch: ...`, code 2). Le résumé par canal a désormais la forme `ch0: sent -, received R, written W, lost L, overruns O, errors E`.

Débit stable ≈ 49 trames/s tout au long de l'enregistrement, `lost 0 | overruns 0` à chaque seconde. Durée murale mesurée : 605,95 s (21:02:21 → 21:12:27, démarrage et finalisation inclus).

**`info`** (code 0) :

```
Format: bglog v1
Start: 2026-11-30T20:02:21.226827Z
Duration: 605.359 s
Frames: 29520
Lost: 0 (0 gaps)
Recovered: no
ch0 pcan:usb1: 29520 frames, 1 ids, load 2.6 %, timestamps hardware, lost 0 (0 gaps)
```

**Dérive (première mesure)** : durée enregistrée 605,359 s contre 605,947 s de durée murale. Les ~0,6 s d'écart entre durée murale et durée enregistrée correspondent au démarrage et à l'arrêt du processus (ouverture du canal, finalisation du fichier), pas à une dérive d'horloge. Charge 2,6 % cohérente avec ~49 trames/s à 250 kbit/s. Le fichier (719 163 octets) n'est pas conservé.

**`--duration 600` → 605 s enregistrées (expliqué, corrigé)** : la boucle de `record` enchaînait 6 000 sommeils relatifs de 100 ms ; sous Windows chacun dépasse d'environ 0,9 ms et l'excédent s'accumulait (≈ 5,4 s sur 10 min). La boucle vise désormais des échéances absolues (`début + n s`), l'excédent ne s'accumule plus. Vérification après correction (2026-11-30, `--duration 20`, réception seule) : code 0, `received 981, written 981, lost 0, overruns 0, errors 0`, `info` : `Duration: 20.038 s`.

### À faire manuellement : débranchement de l'USB

Non automatisable (nécessite une action humaine). Commande :

```powershell
target\release\busgenius.exe record -o debranche.bglog --interface pcan:usb1 --bitrate 250000 --duration 60
# débrancher le câble USB du PCAN-USB pendant l'enregistrement
target\release\busgenius.exe info debranche.bglog
```

Résultat attendu : dans la seconde qui suit le débranchement, `ch0: interface disconnected` sur la sortie d'erreur ; l'enregistrement s'arrête aussitôt par la séquence d'arrêt normale (sans attendre la fin des 60 s), sans plantage ; le résumé `ch0: sent -, received R, written W, lost 0, overruns 0, errors E` est affiché ; **code de sortie 2** ; fichier `debranche.bglog` lisible par `info`, avec `Recovered: no`.

Le cas « DLL absente » n'est pas testé à la main (on ne touche pas à l'installation PEAK) : il est couvert par la CI, dont les runners n'ont pas la DLL.

## Banc B : recette M1 (2 × 1 Mbit/s)

**À exécuter quand le faisceau sera disponible.**

```
  PCAN-USB ────────┬────────────┬──── 120 Ω aux deux extrémités du bus
  (--generate)     │            │
              Pro FD ch1   Pro FD ch2
              (--interface)(--interface)
```

Un seul bus physique à 1 Mbit/s ; le PCAN-USB génère à pleine charge ; les deux canaux du Pro FD enregistrent, soit environ 2 × 8 000 à 9 000 trames/s côté PC (selon le bit stuffing). Terminaisons de 120 Ω aux deux extrémités du bus (≈ 60 Ω mesurés entre CAN_H et CAN_L, bus hors tension). Ce banc teste la charge réelle côté PC (pilote, acquisition, enregistreur) sur deux canaux ; il sert de recette au critère M1 « 2 × 1 Mbit/s » (PERIMETRE_MVP.md §8, à préciser à ce moment).

### Procédure

1. `busgenius list` montre les 3 canaux.
2. Enregistrement d'1 h :

   ```powershell
   busgenius record -o recette.bglog --interface <ProFD ch1> --interface <ProFD ch2> --generate <PCAN-USB> --rate 0 --bitrate 1000000 --duration 3600
   ```

   Critère : code 0, `overruns 0`, `lost 0`.
3. `busgenius check-sequence recette.bglog` : code 0 sur les deux canaux (aucun trou, doublon ni désordre).
4. `busgenius info recette.bglog` : charge ≈ 100 %, `Recovered: no`.
5. Compte rendu : écart de temps entre ch1 et ch2 pour un même compteur, au début et à la fin de l'enregistrement (dérive).

### Gabarit de compte rendu

| Élément | Valeur |
|---|---|
| Date | |
| Version pilote PEAK | |
| Version `PCANBasic.dll` | |
| Firmware PCAN-USB / Pro FD | |
| Durée enregistrée | |
| Trames ch1 | |
| Trames ch2 | |
| Overruns / lost | |
| `check-sequence` (code, trous) | |
| Charge (`info`) | |
| Écart ch1/ch2 au début | |
| Écart ch1/ch2 à la fin | |
| Dérive (fin - début) | |
| Verdict | |

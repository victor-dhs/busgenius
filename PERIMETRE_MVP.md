# Busmaster (Rust) — Périmètre MVP

> Outil de développement CAN open source, écrit en Rust (backend) + Tauri v2 + React/TypeScript (UI).
> Compagnon de l'ingénieur CAN : trace, émission, enregistrement, relecture, décodage DBC, courbes.

| Champ              | Valeur                                                                                                                    |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| Statut du document | Brouillon v0.4                                                                                                            |
| Date               | 2026-11-29                                                                                                                |
| Matériel cible MVP | PEAK PCAN-USB / PCAN-USB FD (PCAN-Basic sous Windows/Linux, MacCAN PCBUSB sous macOS) · **CANable** 1.0 / 2.0 (firmwares candleLight/gs_usb et slcan) |
| OS cibles MVP      | **Prioritaire** : Windows 10/11 x64 · **Best effort** : Linux x64, macOS 13+ (Apple Silicon arm64 et Intel x86_64)         |

---

## 1. Objectif du MVP

Permettre à un ingénieur CAN de **remplacer PCAN-View + un viewer de logs** au quotidien :

1. Se connecter à un bus via un adaptateur PEAK ou CANable, voir le trafic en temps réel, décodé par DBC.
2. Émettre des trames (unitaires et cycliques), y compris au niveau signal via la DBC.
3. Enregistrer une session, la rouvrir, la naviguer et tracer des signaux sur des logs de plusieurs heures sans ralentissement.
4. Importer les logs produits par les outils existants (Vector, PEAK) pour les analyser dans le même outil.

**Différenciation visée** : performances sur gros logs, UX moderne, DBC au centre (lecture _et_ émission), J1939 correctement géré.

### Non-objectifs du MVP

- Remplacer CANalyzer/CANoe (pas de simulation de nœuds, pas de scripting).
- Diagnostic UDS, ODX/CDD, ARXML.
- Édition de DBC.
- Visualiseur VT ISOBUS.

---

## 2. Hypothèses de dimensionnement

| Cas                                  | Débit trames max                                                  | Volume                           |
| ------------------------------------ | ----------------------------------------------------------------- | -------------------------------- |
| CAN classique 1 Mbit/s, 100 % charge | ~7 500 – 9 000 trames/s (111 à 135 bits/trame selon bit stuffing) | —                                |
| J1939 / ISOBUS 250 kbit/s            | ~1 900 – 2 200 trames/s                                           | —                                |
| Log 1 h à 2 000 trames/s             | 7,2 M trames                                                      | ~170 Mo (≈ 24 o/trame classique) |
| CAN FD (64 o, data 2–5 Mbit/s)       | variable                                                          | ×3 à ×5 vs classique             |

**Exigence de dimensionnement MVP** : tenir **2 canaux à 1 Mbit/s à 100 % de charge** sans perte de trame côté acquisition, l'UI restant fluide (≥ 30 fps). Cette exigence porte sur les adaptateurs PCAN ; pour CANable, voir les objectifs spécifiques de l'ADR-011 (limités par le matériel et le firmware).

---

## 3. Décisions d'architecture structurantes

Ces décisions conditionnent tout le reste et doivent être tranchées avant le développement de l'UI. Chacune fera l'objet d'un ADR (`docs/adr/`).

| ID      | Décision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ADR-001 | **Le backend Rust est la source de vérité ; React est un viewport.** Aucune trame n'est poussée une à une en JSON via l'IPC. Le front interroge des snapshots à 30–60 Hz (fenêtre visible de la trace, état du mode fixe, courbes décimées). Transport binaire via `tauri::ipc::Channel` / réponses binaires, par lots.                                                                                                                                                                                                                                                                                                               |
| ADR-002 | **Thread d'acquisition dédié, non bloquant.** Driver → ring buffer → fan-out (canaux `crossbeam`) vers enregistreur, décodeur, statistiques. L'acquisition ne perd jamais une trame à cause de l'UI. Compteur de trames perdues exposé si un consommateur décroche.                                                                                                                                                                                                                                                                                                                                                                   |
| ADR-003 | **Modèle de trame FD-ready dès le départ** : payload jusqu'à 64 o, flags BRS/ESI/RTR/IDE, horodatage matériel en µs (u64), canal, direction Rx/Tx, trames d'erreur.                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ADR-004 | **Abstraction driver** : trait `CanInterface` (`open`, `close`, `recv`, `send`, `status`, `capabilities`). Implémentations MVP : `pcan` (FFI, chargement dynamique de `PCANBasic.dll` sous Windows, `libpcanbasic.so` sous Linux, `libPCBUSB.dylib` sous macOS — API quasi identique, cf. ADR-010), `gsusb` et `slcan` (CANable, cf. ADR-011) et **`virtual`** (bus virtuel loopback multi-nœuds) pour tests et CI sans matériel.                                                                                                                                                                                                                                                |
| ADR-005 | **Cœur indépendant de Tauri.** Workspace Cargo multi-crates ; l'app Tauri n'est qu'un adaptateur. Permet tests headless et un CLI.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ADR-006 | **Format natif simple** : fichier binaire append-only, découpé en chunks, avec index temps → offset. Interopérabilité assurée par import/export, pas par le format natif. MF4 non écrit nativement au MVP.                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ADR-007 | **Courbes décimées côté Rust** : le front demande `(signaux, t0, t1, largeur_px)`, le backend renvoie un min/max par pixel. Rendu front via uPlot (ou WebGL). Pas de lib de charts généraliste (Recharts, Chart.js).                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ADR-008 | **Décodage signal à la demande, cache colonnaire** par signal et par fichier. Pas de décodage complet du log à l'ouverture.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ADR-009 | **Base de temps** : horodatage matériel de l'adaptateur (PCAN, gs_usb), t0 de session commun au live et à l'enregistrement. Si l'adaptateur n'offre qu'un horodatage grossier (slcan : ms) ou aucun, horodatage hôte monotone à la réception, la qualité de la base de temps étant enregistrée dans le log et affichée.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ADR-010 | **Support macOS (best effort MVP, non prioritaire)** via la bibliothèque **MacCAN PCBUSB** (UV Software, référencée par PEAK) : driver user-space, sans extension noyau, PCAN-USB (CAN 2.0) et PCAN-USB FD (CAN 2.0 + FD). Bibliothèque closed source, **non embarquée** dans l'installeur : installée par l'utilisateur, détectée au lancement (message guidé si absente). Les écarts d'API avec PCAN-Basic sont absorbés dans le driver `pcan` et exposés via `capabilities()` ; toute fonction non fournie par PCBUSB est dégradée proprement (désactivée dans l'UI ou calculée en logiciel). Licence PCBUSB à valider avant release. |
| ADR-011 | **Support CANable** (adaptateur open hardware USB, STM32) via deux drivers Rust natifs, **sans DLL tierce**, sur Windows, macOS et Linux : **`gsusb`** (firmware candleLight, protocole binaire gs_usb, en userspace via la crate `nusb` ; WinUSB installé automatiquement sous Windows grâce aux descripteurs MS OS du firmware, aucun driver sous macOS) — **driver recommandé** : horodatage matériel µs, listen-only, trames d'erreur ; **`slcan`** (firmware livré d'origine, protocole ASCII Lawicel sur port série USB CDC, via la crate `serialport`) — support de base pour ne pas obliger l'utilisateur à reflasher : horodatage ms, état du bus limité. CAN FD uniquement sur CANable 2.0 et selon le firmware (à valider). Les fonctions absentes (TEC/REC, charge bus, bit timing custom selon firmware) sont signalées via `capabilities()` et calculées en logiciel quand c'est possible. Objectifs de débit : `gsusb` 1 canal à 1 Mbit/s 100 % sans perte côté hôte (overrun firmware remonté s'il survient) ; `slcan` 500 kbit/s 100 %, 1 Mbit/s en best effort. |

### Organisation du workspace

```
crates/
  core/      # modèle de trame, timestamps, types communs
  drivers/   # trait CanInterface + pcan + gsusb + slcan + virtual
  dbc/       # parsing (crate can-dbc), compilation en tables de décodage, encode/decode
  logio/     # format natif + import ASC/BLF/TRC + export ASC/CSV
  engine/    # acquisition, ring buffer, enregistreur, stats, émission cyclique, décimation
  cli/       # outil en ligne de commande (record, convert, info)
app/         # front React + TypeScript (Vite)
  src-tauri/ # adaptateur Tauri (commandes, channels)
```

---

## 4. Fonctionnalités MVP (P0)

Statuts : `todo` · `wip` · `done`. Chaque fonctionnalité a un identifiant stable pour le suivi des specs.

### 4.1 Connexion & état du bus

| ID       | Fonctionnalité                                                                  | Critère d'acceptation                                                      | Statut |
| -------- | ------------------------------------------------------------------------------- | -------------------------------------------------------------------------- | ------ |
| F-CON-01 | Détection et sélection des adaptateurs PCAN et CANable connectés                | Liste à jour sans redémarrer l'app (branchement à chaud)                   | todo   |
| F-CON-02 | Configuration du débit CAN classique (125k, 250k, 500k, 1M + custom bit timing) | Connexion effective aux débits standards                                   | todo   |
| F-CON-03 | Configuration CAN FD (débit nominal + data)                                     | Réception de trames FD 64 o avec BRS                                       | todo   |
| F-CON-04 | Mode écoute seule (listen-only)                                                 | Aucune trame ni ACK émis ; avertissement UI si aucun autre nœud n'acquitte | todo   |
| F-CON-05 | État du contrôleur : TEC/REC, error active/passive, bus-off, overrun            | Affichage temps réel + historisation dans le log                           | todo   |
| F-CON-06 | Charge du bus (%)                                                               | Écart < 2 % vs PCAN-View sur un même trafic                                | todo   |
| F-CON-07 | Bus virtuel                                                                     | Deux instances/canaux virtuels échangent des trames ; utilisable en CI     | todo   |
| F-CON-08 | CANable : détection automatique du firmware (candleLight/gs_usb ou slcan) et choix du driver | Adaptateur reconnu sans configuration manuelle ; capacités affichées ; lien d'aide pour passer en candleLight si slcan | todo   |

### 4.2 Trace

| ID       | Fonctionnalité                                                        | Critère d'acceptation                                         | Statut |
| -------- | --------------------------------------------------------------------- | ------------------------------------------------------------- | ------ |
| F-TRC-01 | Mode défilant chronologique                                           | Liste virtualisée, fluide à 9 000 trames/s                    | todo   |
| F-TRC-02 | Mode fixe (une ligne par ID) : dernière valeur, compteur, période     | Mise à jour ≥ 10 Hz sans saccade                              | todo   |
| F-TRC-03 | Pause / reprise de l'affichage (l'acquisition continue)               | Aucune trame perdue pendant la pause                          | todo   |
| F-TRC-04 | Filtres : ID, plage d'ID, masque, direction, canal                    | Filtres combinables, appliqués côté backend                   | todo   |
| F-TRC-05 | Vue décodée : arbre message → signaux (valeur physique, unité, VAL\_) | Cohérent avec le décodage CANalyzer sur les logs de référence | todo   |
| F-TRC-06 | Affichage des trames d'erreur et événements bus                       | Visibles et filtrables                                        | todo   |

### 4.3 Émission

| ID      | Fonctionnalité                                                         | Critère d'acceptation                                               | Statut |
| ------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------- | ------ |
| F-TX-01 | Émission de trame unitaire (ID, std/ext, DLC, data, FD/BRS)            | Trame vue par un second adaptateur                                  | todo   |
| F-TX-02 | Émission cyclique (période par trame, start/stop individuel et global) | Jitter < 1 ms à 10 ms de période sous Windows                       | todo   |
| F-TX-03 | Édition au niveau signal via la DBC (encodage)                         | Valeur physique → trame correcte, y compris Motorola et multiplexés | todo   |
| F-TX-04 | Liste d'émission sauvegardée dans la session                           | Restaurée à la réouverture                                          | todo   |

### 4.4 DBC

| ID       | Fonctionnalité                                                                                                                 | Critère d'acceptation                          | Statut |
| -------- | ------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------- | ------ |
| F-DBC-01 | Chargement de une ou plusieurs DBC par canal                                                                                   | Conflits d'ID signalés                         | todo   |
| F-DBC-02 | Décodage Intel et Motorola, signés, IEEE float/double, facteur/offset                                                          | 100 % des cas de la suite de référence passent | todo   |
| F-DBC-03 | Signaux multiplexés (simple ; multiplexage étendu `SG_MUL_VAL_` en best effort)                                                | —                                              | todo   |
| F-DBC-04 | Tables de valeurs (`VAL_`)                                                                                                     | Affichage texte de l'énumération               | todo   |
| F-DBC-05 | **Matching J1939** : correspondance sur le PGN (masquage priorité + adresse source) pour les messages `VFrameFormat = J1939PG` | Décodage correct quel que soit le SA émetteur  | todo   |
| F-DBC-06 | Application de la DBC en live et sur log (y compris log importé)                                                               | Changement de DBC sans recharger le log        | todo   |

### 4.5 Enregistrement & logs

| ID       | Fonctionnalité                                                   | Critère d'acceptation                           | Statut |
| -------- | ---------------------------------------------------------------- | ----------------------------------------------- | ------ |
| F-LOG-01 | Start/stop enregistrement au format natif                        | 0 trame perdue sur 1 h à 2 × 1 Mbit/s 100 %     | todo   |
| F-LOG-02 | Ouverture d'un log natif                                         | Ouverture d'un log 1 h (7 M trames) < 3 s       | todo   |
| F-LOG-03 | Import **Vector ASC**                                            | Logs CANalyzer de référence importés sans écart | todo   |
| F-LOG-04 | Import **Vector BLF** (CAN/CAN FD, objets compressés)            | idem                                            | todo   |
| F-LOG-05 | Import **PEAK TRC** (versions 1.1 à 2.1)                         | idem                                            | todo   |
| F-LOG-06 | Export ASC                                                       | Relu sans erreur par CANalyzer                  | todo   |
| F-LOG-07 | Export CSV de signaux décodés (plage de temps, liste de signaux) | —                                               | todo   |
| F-LOG-08 | Navigation dans un log : trace à un instant t, saut temporel     | Synchronisée avec le curseur des courbes        | todo   |

### 4.6 Courbes

| ID       | Fonctionnalité                                                    | Critère d'acceptation                                  | Statut |
| -------- | ----------------------------------------------------------------- | ------------------------------------------------------ | ------ |
| F-PLT-01 | Courbes hors ligne sur log                                        | Zoom/pan fluide (≥ 30 fps) sur 10 signaux × 1 h de log | todo   |
| F-PLT-02 | Courbes live (fenêtre glissante configurable)                     | 10 signaux à 100 Hz sans saccade                       | todo   |
| F-PLT-03 | Glisser-déposer d'un signal depuis l'arbre DBC                    | —                                                      | todo   |
| F-PLT-04 | Plusieurs axes Y / plusieurs panneaux empilés à axe X synchronisé | —                                                      | todo   |
| F-PLT-05 | Curseurs de mesure (2 curseurs, Δt, Δvaleur)                      | —                                                      | todo   |
| F-PLT-06 | Signaux d'énumération affichés en escalier avec libellés          | —                                                      | todo   |

### 4.7 Statistiques

| ID       | Fonctionnalité                                                                             | Critère d'acceptation        | Statut |
| -------- | ------------------------------------------------------------------------------------------ | ---------------------------- | ------ |
| F-STA-01 | Trames/s par ID                                                                            | —                            | todo   |
| F-STA-02 | Période min/moy/max et jitter par ID                                                       | —                            | todo   |
| F-STA-03 | Détection de message absent / timeout (vs cycle DBC `GenMsgCycleTime` ou période observée) | Alerte visible dans la trace | todo   |

### 4.8 Session / projet

| ID       | Fonctionnalité                                                                  | Critère d'acceptation                           | Statut |
| -------- | ------------------------------------------------------------------------------- | ----------------------------------------------- | ------ |
| F-SES-01 | Fichier de session (canaux, DBC, filtres, liste d'émission, layout des courbes) | Restauration complète à l'ouverture             | todo   |
| F-SES-02 | Chemins relatifs dans la session                                                | Session portable avec ses DBC dans un dépôt git | todo   |

### 4.9 CLI

| ID       | Fonctionnalité                                           | Critère d'acceptation | Statut |
| -------- | -------------------------------------------------------- | --------------------- | ------ |
| F-CLI-01 | `record` : enregistrement headless                       | —                     | todo   |
| F-CLI-02 | `convert` : conversion entre formats supportés           | —                     | todo   |
| F-CLI-03 | `info` : résumé d'un log (durée, nb trames, IDs, charge) | —                     | todo   |

---

## 5. Post-MVP

A prioriser ensuite (P0,P1...)
Ajouter ici toutes idées de features/améliorations.

- Réassemblage transport : **ISO-TP** (ISO 15765-2) et **J1939 TP** (BAM / CMDT), affichage des messages reconstitués.
- Multi-canal avancé (vues fusionnées, mapping DBC par canal).
- Rejeu d'un log sur le bus (temps réel, accéléré, filtré).
- Recherche / déclencheur dans les logs (« premier instant où signal X > seuil »).
- Enregistrement sur déclencheur avec pré-trigger (ring buffer).
- Export MF4 (ASAM MDF 4).
- Import de bases `.sym` (PEAK) et `.kcd`.
- Driver SocketCAN (Linux).
- Scripting embarqué (Rhai) : simulation de nœuds, réponses automatiques, tests (équivalent partiel CAPL).
- Client UDS (ISO 14229) basique : sessions, lecture DID, DTC.
- Décodage J1939 DM1 / DTC.
- Drivers Kvaser, Vector XL.
- Panneaux personnalisables (jauges, boutons d'émission).
- **Filtres par entrée** (F-TRC-04) : remplacer le jeu unique de critères combinés en ET (`TraceFilter`) par une liste d'entrées, chacune avec son ID ou sa plage, son format (std / ext / any), sa direction et son canal ; une trame est « listée » si elle correspond à au moins une entrée, puis le mode global masque les entrées listées ou ne montre qu'elles. Permet par exemple « `100` standard ou `18FEF100` étendu », impossible aujourd'hui (format et direction s'appliquent à toutes les trames, et un `100` std et ext ont le même ID brut). Côté Rust : `FilterEntry { ids, format, direction, channel }`, `TraceFilter { entries, mode: Hide | Only, kinds, mask }`, commande `set_filter(entries, mode, kinds, mask)` ; côté front, chaque ligne de la liste d'IDs reçoit ses propres critères et le calcul des plages complémentaires (`rulesToIdList`) disparaît.

### Hors périmètre identifié (projets à part entière)

ARXML, ODX/PDX, éditeur de DBC, visualiseur VT ISOBUS, CANoe-like (simulation complète).

---

## 6. Points de vigilance techniques

1. **Numérotation des bits Motorola** dans les DBC : première source de bugs de décodage. Constituer une **suite de référence** (DBC + logs + valeurs attendues exportées de CANalyzer) avant d'écrire le décodeur.
2. **J1939** : un matching sur l'ID 29 bits exact ne décode rien sur une vraie machine (SA variable). Cf. F-DBC-05.
3. **Listen-only** : si l'outil est le seul autre nœud, l'émetteur n'a pas d'ACK et passe en erreur. Le signaler.
4. **Timestamps** : ne jamais utiliser l'horloge OS pour horodater les trames reçues quand un horodatage matériel existe ; gérer le rebouclage des compteurs matériels (PCAN ; gs_usb 32 bits µs ≈ 71 min ; slcan 0–59 999 ms ≈ 60 s).
5. **IPC Tauri** : mesurer tôt (bench dédié) le débit réel des `Channel` binaires sous Windows/WebView2 (cible prioritaire) ; macOS/WKWebView et Linux/WebKitGTK en best effort (moteurs différents, performances différentes).
6. **BLF** : format propriétaire partiellement documenté, objets compressés zlib ; prévoir un corpus de fichiers de test réels.
7. **Émission cyclique** : la résolution du timer OS limite la précision ; sous Windows timer haute résolution, sous macOS thread à QoS élevée (`USER_INTERACTIVE`) + `mach_wait_until` ; planification côté driver si disponible.
8. **macOS / PCBUSB** (best effort) : l'API est « presque » compatible PCAN-Basic. À vérifier sur matériel réel quand le support macOS sera traité : énumération et branchement à chaud (F-CON-01), listen-only (F-CON-04), TEC/REC et état du contrôleur (F-CON-05), bit timing custom et FD (F-CON-02/03), résolution et rebouclage des timestamps (ADR-009). Prévoir un calcul logiciel de la charge bus (F-CON-06) si non fourni.
9. **Distribution macOS** (best effort) : signature Developer ID + notarisation Apple obligatoires pour un lancement sans blocage Gatekeeper ; build `aarch64-apple-darwin` (universal binary optionnel pour Intel).
10. **CANable** : le matériel est open source et décliné en nombreux clones, avec des firmwares de versions variées ; constituer une matrice de compatibilité (CANable 1.0 STM32F042, CANable 2.0 STM32G431, versions de firmware testées). Sous Linux, le driver noyau `gs_usb` capture le périphérique : détacher le driver noyau pour l'accès userspace, ou passer par SocketCAN (post-MVP). Mesurer tôt le débit réel en slcan (protocole ASCII) et les overruns firmware à 1 Mbit/s.

---

## 7. Stratégie de test

- Tests unitaires des crates `core`, `dbc`, `logio` sans matériel.
- Tests d'intégration sur **bus virtuel** (émission ↔ réception, enregistrement ↔ relecture) en CI, bloquants sur **Windows x64** (runner GitHub `windows-latest`) ; macOS (`macos-latest`) et Linux (`ubuntu-latest`) en complément, non bloquants.
- Suite de référence DBC/logs versionnée (`tests/fixtures/`), comparée aux sorties CANalyzer.
- Benchmarks (`criterion`) : décodage, écriture log, décimation, débit IPC. Seuils de régression en CI.
- Tests matériels PCAN et CANable (firmwares candleLight et slcan) manuels documentés (checklist de release), **exécutés sur Windows** (macOS et Linux quand c'est possible), tant qu'aucun banc automatisé n'existe.

---

## 8. Ordre de développement

| Jalon | Contenu                                                                                                                                  | Validation                                                                                         |
| ----- | ---------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| M0    | Workspace, `core` (modèle de trame), driver `virtual`, CI Windows (macOS et Linux en best effort)                                       | Tests verts en CI sous Windows                                                                     |
| M1    | Driver `pcan` (PCAN-Basic ; PCBUSB en best effort), drivers CANable `gsusb` + `slcan`, `engine` (acquisition + ring buffer), format natif, CLI `record`/`info` | 1 h à 2 × 1 Mbit/s sans perte, sous Windows ; CANable conforme aux objectifs ADR-011, matrice de compatibilité CANable documentée |
| M2    | App Tauri minimale : connexion, trace défilante + fixe, filtres, état du bus                                                             | Fluide à 9 000 trames/s                                                                            |
| M3    | `dbc` : parsing, décodage, J1939, vue décodée                                                                                            | Suite de référence 100 %                                                                           |
| M4    | Émission unitaire, cyclique, au niveau signal                                                                                            | Jitter < 1 ms à 10 ms                                                                              |
| M5    | Courbes **hors ligne** + décimation + navigation log                                                                                     | Zoom fluide sur 1 h × 10 signaux                                                                   |
| M6    | Courbes live, statistiques                                                                                                               | —                                                                                                  |
| M7    | Imports ASC / BLF / TRC, exports ASC / CSV, sessions                                                                                     | Corpus de référence importé sans écart                                                             |
| M8    | Stabilisation, packaging (installeur Windows ; `.dmg` macOS signé et notarisé en best effort), documentation → **v0.1.0** | Checklist de release sous Windows                                                                  |

Les courbes hors ligne (M5) passent avant le live (M6) : c'est là que la décimation est validée.

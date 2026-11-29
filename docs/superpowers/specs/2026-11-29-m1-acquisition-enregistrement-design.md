# M1 étape 1 — Acquisition par lots, format natif, `record` / `info`

| Champ  | Valeur                                                         |
| ------ | -------------------------------------------------------------- |
| Statut | Proposé                                                        |
| Date   | 2026-11-29                                                     |
| Jalon  | M1 (partie sans matériel), cf. [PERIMETRE_MVP.md §8](../../../PERIMETRE_MVP.md) |
| ADR    | ADR-001, ADR-002, ADR-006, ADR-009                             |

## 1. Intention

Aujourd'hui, [`Acquisition`](../../../crates/engine/src/acquisition.rs) lit une interface, **compte** les trames et les jette. Cette étape fait passer les trames dans la vraie chaîne de l'ADR-002 — driver → historique récent → distribution vers des consommateurs → enregistreur sur disque — et la valide sur le bus virtuel, **sans matériel**, avant d'écrire les drivers PCAN/CANable.

Pourquoi maintenant : l'exigence la plus risquée du MVP (« 2 canaux à 1 Mbit/s à 100 % de charge, 0 trame perdue sur 1 h », F-LOG-01) dépend surtout de cette architecture, pas du driver. La valider en CI d'abord permet de brancher ensuite le driver `pcan` sur une chaîne déjà éprouvée, et M2 (trace UI) lira directement l'historique produit ici.

Succès :

- un enregistrement de 2 canaux virtuels à ~9 000 trames/s chacun, sans aucune trame perdue, vérifié trame par trame à la relecture ;
- un fichier qui reste exploitable si l'application plante ou si la machine s'éteint pendant l'enregistrement (perte ≤ ~1 s) ;
- `busgenius record` et `busgenius info` utilisables à la main.

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs**

1. `engine` : acquisition par **lots partagés** avec fan-out vers N abonnés, comptage des pertes par abonné, historique des trames récentes.
2. `logio` : écriture et lecture du **format natif** v1 (ADR-006), récupérable après crash.
3. `engine` : `Recorder`, thread qui écrit sur disque les lots reçus d'un ou plusieurs canaux.
4. `cli` : `record` (source : bus virtuel) et `info`.
5. Test de charge 2 × ~9 000 trames/s : version courte en CI, version 1 h lancée à la main.

**Non-objectifs (étapes suivantes)**

- Drivers matériels (`pcan`, `gsusb`, `slcan`) — étape 2 de M1.
- Relecture triée par temps fusionnant plusieurs canaux, navigation à l'instant t (F-LOG-08), ouverture d'un log 1 h en < 3 s (F-LOG-02) — le format le permet (index), l'implémentation vient en M2/M5.
- Commande `convert`, imports/exports ASC/BLF/TRC/CSV (M7).
- Bouton d'enregistrement dans l'UI Tauri (M2). L'app doit seulement continuer à compiler et fonctionner.
- Compression des blocs.

**Anti-objectifs (échec même si « ça marche »)**

- Une perte de trame **silencieuse** : toute trame jetée doit être comptée et visible (stats, résumé `record`, sortie `info` si applicable).
- L'acquisition ralentie ou bloquée par un consommateur lent (disque, UI) : elle ne fait jamais d'envoi bloquant.
- Un fichier entier perdu à cause d'un plantage.
- Un format qui ne restitue pas exactement les trames (perte du canal, de la direction, d'un flag, du DLC d'une trame remote…).

## 3. Contraintes

- Workspace existant : Rust édition 2024, `unsafe_code = deny`, `missing_docs = warn`, clippy `-D warnings`, tests d'intégration dans `crates/*/tests/`.
- Dépendances déjà présentes : `crossbeam-channel`, `thiserror`, `anyhow`, `clap`. Ajout autorisé : `crc32fast` (CRC des blocs), `tempfile` en dev-dependency. Toute autre dépendance : choix du builder, à justifier.
- Windows est la seule cible bloquante (CI `windows-latest`) ; le code reste portable (pas d'API Windows spécifique).
- Le bus virtuel a des files **non bornées** : il ne perd jamais de trame. Les pertes testées sont donc celles de la distribution et de l'enregistreur.
- Granularité du timer Windows (~1 à 15 ms) : le générateur émet par rafales pour tenir son débit moyen. C'est acceptable et représentatif (les adaptateurs livrent aussi par paquets).

## 4. Approches envisagées

| Approche | Principe | Pour | Contre |
| --- | --- | --- | --- |
| 1. File par abonné, trame par trame | `try_send` de chaque trame dans un canal `crossbeam` borné par abonné ; historique dans un `Mutex<VecDeque<CanFrame>>` | La plus simple, littéralement l'ADR-002 | 1 opération de file par trame et par abonné ; M2 devra reconstituer des lots |
| **2. Lots partagés (retenue)** | L'acquisition accumule les trames en lots (`Arc<[CanFrame]>`), envoyés à chaque abonné via un canal borné ; l'historique garde les derniers lots | ~100× moins d'opérations de file ; fan-out quasi gratuit (clone d'`Arc`) ; l'enregistreur écrit naturellement par blocs ; colle à l'ADR-001 (le front lit des lots) | ≤ 10 ms de latence ; un peu plus de code que la 1 |
| 3. Anneau sans verrou + curseur par consommateur (disruptor) | Une seule copie, chaque consommateur avance à son rythme | Le plus performant | Délicat à écrire, demande de l'`unsafe` (interdit) ou une dépendance ; surdimensionné pour ~18 000 trames/s |

**Choix : approche 2**, retenue par Victor. Raison : à peine plus complexe que la 1 et c'est la forme dont M2 et l'enregistreur ont besoin de toute façon.

**Récupération après crash : option A**, retenue par Victor (blocs autonomes, index final reconstructible), plutôt que B (index écrit seulement à la fermeture, fichier inutilisable après un plantage).

**Trames perdues par l'enregistreur : marqueur de trou dans le fichier**, retenu par Victor, plutôt qu'un simple total dans le pied (perdu avec le pied en cas de crash, et sans position) ou rien du tout (fichier troué qui a l'air complet, contraire à l'anti-objectif « jamais de perte silencieuse »).

## 5. Conception

### 5.1 `engine` — acquisition par lots

**Lot.** Type `Batch` : numéro de séquence `u64` propre à l'acquisition (croissant, sans trou côté émetteur), canal `u8`, `first_frame_index: u64` (nombre de trames émises par cette acquisition avant ce lot) et `frames: Arc<[CanFrame]>`. Clonable à coût constant. `first_frame_index` permet à tout abonné de savoir **exactement** combien de trames il a manquées entre deux lots reçus, sans état propre à l'abonné (c'est ce qu'utilise l'enregistreur pour écrire ses marqueurs de trou, §5.3). *(Choix du rédacteur.)*

**Formation des lots.** Le thread d'acquisition ajoute chaque trame reçue au lot courant et l'émet quand l'une des conditions est vraie :

- le lot atteint `batch_max_frames` (défaut **256**) ;
- le lot non vide a plus de `batch_max_age` (défaut **10 ms**) — vérifié aussi quand `recv` expire sans trame, pour qu'un trafic faible sorte quand même en ≤ ~20 ms ;
- l'acquisition s'arrête (le lot partiel est émis, jamais perdu).

**Canal.** L'acquisition reçoit un numéro de canal dans sa configuration et l'applique à chaque trame (`with_channel`). Les drivers n'ont donc pas à le connaître. *(Choix du rédacteur.)*

**Configuration.** Une structure `AcquisitionConfig { channel, batch_max_frames, batch_max_age, history_frames, timestamp_source, time_offset_us }` avec `Default`. `Acquisition::spawn(interface, config)`. Le builder peut garder un raccourci pour l'ancien appel.

**Base de temps.** *(Choix du rédacteur.)* Contrat des drivers : ils livrent un horodatage `u64` en µs, monotone, sur **leur propre origine**, rebouclages des compteurs matériels déjà dépliés par le driver. L'acquisition convertit en « µs relatives au t0 de session » en appliquant `time_offset_us` (`i64`, saturé à 0), comme elle applique le canal. `timestamp_source` (matériel / hôte monotone / hôte grossier) est porté par la configuration et repris dans l'en-tête du fichier. Pour le bus virtuel à époque commune, `time_offset_us = 0` et `timestamp_source = matériel`. Le calcul de l'offset pour un adaptateur réel est l'affaire de l'étape 2 ; cette règle est à reporter dans la doc du trait `CanInterface`.

**Abonnés (fan-out).**

- Un abonné est un `Sender<Batch>` borné accompagné de compteurs partagés de **trames** perdues, **un par canal** (par exemple un tableau de 256 `AtomicU64`, ou une petite table). *(Choix du rédacteur : on garde une seule file pour l'enregistreur multi-canal.)*
- On peut abonner un même canal récepteur à **plusieurs** acquisitions (c'est ainsi que l'enregistreur reçoit 2 canaux sur une seule file). Forme d'API suggérée : un type `Tap` (sender + compteur de pertes) créé à côté de son `Receiver`, et `acquisition.subscribe(&tap)` ; le builder peut ajuster la forme.
- Abonnement possible à tout moment, y compris pendant l'acquisition (un abonné reçoit les lots émis après son abonnement).
- Envoi : `try_send`. File pleine → le lot n'est pas envoyé à cet abonné et son compteur du canal concerné augmente du nombre de trames du lot. Abonné déconnecté (receiver lâché) → retiré silencieusement.
- Exception à l'arrêt : le **dernier** lot (éventuellement vide) est envoyé avec un envoi bloquant borné (≤ 1 s), pour que l'abonné connaisse le `first_frame_index` final et détecte les pertes de fin d'enregistrement. L'acquisition s'arrêtant, ce blocage ne retarde aucune réception.
- L'acquisition ne conserve pas de sender vers ses abonnés au-delà de sa durée de vie : quand toutes les acquisitions d'un abonné sont arrêtées, son `Receiver` voit la déconnexion (c'est le signal de fin de l'enregistreur).

**Historique récent (le « ring buffer »).** L'acquisition garde les derniers lots émis tant que leur total ne dépasse pas `history_frames` (défaut **100 000** trames, ≈ 9 Mo), dans une structure partagée protégée par un verrou (≈ 100 accès/s côté acquisition, négligeable). Méthode `recent(max_frames) -> Vec<CanFrame>` : les dernières trames, dans l'ordre de réception. M2 s'en servira pour la trace ; le builder peut retourner des lots plutôt que des trames si c'est plus naturel, tant que l'ordre est garanti.

**Statistiques.** `AcquisitionStats` garde `frames_rx`, `frames_per_sec`, `errors` et ajoute `batches`. Les pertes sont lues sur chaque `Tap`.

### 5.2 `engine` — générateur

- Le générateur prend un débit et un **canal** ; la charge utile reste le compteur `n` sur 8 octets little-endian (déjà le cas), ce qui permet de détecter tout trou ou doublon à la relecture.
- Pour partager le t0 de session entre plusieurs bus virtuels (ADR-009), `VirtualBus` gagne un constructeur prenant une époque commune (`Instant`). *(Choix du rédacteur.)*

### 5.3 `engine` — `Recorder`

- `Recorder::spawn(writer: logio::LogWriter, receiver: Receiver<Batch>) -> Recorder` (forme indicative) : un thread dédié qui écrit chaque lot reçu.
- Se termine proprement soit sur `stop()`, soit quand le `Receiver` est déconnecté (toutes les acquisitions arrêtées) ; dans les deux cas il vide ce qui reste dans la file, écrit le dernier bloc, l'index et le pied de fichier.
- **Marqueurs de trou.** Il suit, par canal, le prochain `first_frame_index` attendu. Si un lot arrive avec un index supérieur, il écrit d'abord un marqueur de trou (§5.4) : canal, nombre de trames manquées, horodatage = celui de la première trame du lot reçu (ou de la dernière trame écrite du canal si le lot est vide). Les trames perdues avant que l'enregistreur ne reçoive son premier lot d'un canal ne comptent pas (l'enregistrement commence à son premier lot).
- `stop()` retourne un résumé **par canal** : trames écrites, trames perdues (marquées), plus le total d'octets écrits et la durée couverte.
- Une erreur d'écriture (disque plein…) arrête l'enregistrement et est remontée par `stop()` ; elle n'arrête pas l'acquisition.

### 5.4 `logio` — format natif v1

Fichier binaire, **little-endian**, extension `.bglog`. Trois parties : en-tête, blocs, puis index + pied (absents si l'écriture a été interrompue).

**En-tête de fichier**

| Champ | Type | Détail |
| --- | --- | --- |
| magic | 8 o | `BGLOG\0\r\n` (le `\r\n` détecte une corruption en mode texte) |
| version | u16 | `1` |
| header_len | u32 | longueur totale de l'en-tête, pour pouvoir l'étendre |
| start_unix_us | i64 | heure murale UTC du début de session (t0), en µs |
| channel_count | u8 | puis une entrée par canal : |
| ↳ channel | u8 | numéro de canal |
| ↳ bitrate | u32 | bit/s nominal |
| ↳ data_bitrate | u32 | 0 si CAN classique |
| ↳ timestamp_source | u8 | `0` matériel, `1` hôte monotone, `2` hôte grossier (ms) — qualité de la base de temps, ADR-009 |
| ↳ name | u8 + UTF-8 | libellé (ex. `virtual:0`), ≤ 255 o |

Les horodatages des trames sont en µs **relatifs à t0**.

**Bloc** (autonome)

| Champ | Type | Détail |
| --- | --- | --- |
| magic | 4 o | `CHNK` |
| seq | u32 | numéro du bloc, à partir de 0 |
| record_count | u32 | trames + marqueurs de trou |
| frame_count | u32 | trames seules |
| payload_len | u32 | octets d'enregistrements qui suivent |
| ts_min, ts_max | u64, u64 | bornes des horodatages du bloc |
| crc32 | u32 | CRC32 (`crc32fast`) de l'en-tête de bloc (hors ce champ) **et** du payload |
| payload | | `record_count` enregistrements |

Un bloc se ferme dès qu'il atteint **64 Kio** de payload ou **1 s** depuis sa première trame. Les trames sont écrites dans l'ordre d'arrivée : avec 2 canaux, l'horodatage n'est pas monotone d'un bloc à l'autre, d'où `ts_min`/`ts_max` par bloc.

**Enregistrement de trame** — 15 o + données (23 o pour une trame classique de 8 o, conforme à l'hypothèse de ~24 o/trame du périmètre)

| Champ | Type | Détail |
| --- | --- | --- |
| timestamp_us | u64 | |
| id | u32 | bits 0–28 : identifiant, bit 31 : identifiant étendu |
| channel | u8 | |
| flags | u8 | bits de `FrameFlags` (FD, BRS, ESI, RTR, ERROR) + bit 7 : direction (`1` = Tx) |
| len | u8 | longueur des données ; pour une trame remote : le DLC demandé, sans données |
| data | `len` o | absent pour remote et erreur |

**Marqueur de trou** — même gabarit de 15 o, sans données : `flags` bit 6 = `1` (« trou ») et aucun autre bit, `id` = nombre de trames perdues (`u32`, un trou plus grand est découpé en plusieurs marqueurs), `channel` = canal concerné, `timestamp_us` = position du trou, `len` = 0. Le lecteur l'expose comme un événement distinct, jamais comme une trame.

**Exigence : aller-retour exact.** Toute `CanFrame` valide écrite puis relue est strictement égale (`==`) à l'originale. Le décodage passe par les constructeurs de `core` (qui garantissent les invariants) ; un enregistrement incohérent (flags impossibles, longueur FD invalide…) est une erreur de lecture, jamais une trame fabriquée. Aujourd'hui ESI ne peut pas être positionné par l'API de `core` : le builder ajoute le moyen de le faire sur une trame FD (les drivers en auront besoin aussi).

**Index + pied** (écrits à la fermeture)

- Index : `entry_count u32` puis, par bloc, `offset u64, ts_min u64, ts_max u64, frame_count u32`.
- Pied : magic `BGIDX\0\r\n`, `index_offset u64`, `total_frames u64`, `total_lost u64` (somme des marqueurs de trou), `crc32 u32` de l'index ; c'est la **dernière** chose du fichier, de taille fixe, donc lisible en lisant la fin du fichier.

**Durabilité.** Chaque bloc fermé est écrit en entier puis vidé vers l'OS ; `sync_data` au plus une fois par seconde (couvre la coupure de courant, perte ≤ ~1 s) et à la fermeture.

**Lecture et récupération.**

- `LogReader::open(path)` lit l'en-tête puis le pied. Pied valide → index utilisé tel quel.
- Pied absent ou invalide → **mode récupéré** : parcours séquentiel des blocs, arrêt au premier bloc tronqué ou dont le CRC est faux ; l'index est reconstruit en mémoire. Le lecteur expose `recovered: bool` et le nombre d'octets ignorés en fin de fichier. Le fichier n'est **pas** modifié à la lecture.
- Un bloc corrompu au milieu d'un fichier avec pied valide : erreur explicite (pas de saut silencieux).
- API : en-tête, liste des blocs (index), itérateur sur tous les événements dans l'ordre du fichier (`Frame(CanFrame)` ou `Gap { channel, timestamp_us, lost }`), itérateur sur les événements d'un bloc ; un raccourci « trames seules » est bienvenu.
- Version de format inconnue : erreur claire.

### 5.5 `cli`

**`busgenius record`**

```
busgenius record -o session.bglog [--channels 2] [--rate 9000] [--duration 60] [--bitrate 1000000]
```

- Source : bus virtuel uniquement pour cette étape — un `VirtualBus` (époque commune) et un générateur par canal, une acquisition par canal, un seul `Recorder`. L'option de source (`--virtual` implicite) est conçue pour accueillir `--interface pcan:…` à l'étape 2.
- Affiche chaque seconde : trames reçues par canal, débit, trames perdues.
- Ctrl+C arrête proprement (fermeture du fichier avec index) ; sinon arrêt après `--duration`.
- Arrêt : générateurs d'abord, attente que les acquisitions aient tout reçu (comme `demo`), puis acquisitions, puis enregistreur.
- Résumé final : émises / reçues / écrites / perdues par canal. **Code de sortie non nul si une trame a été perdue.**

**`busgenius info <fichier>`**

- Version de format, t0 (date lisible), durée, nombre total de trames, trames par canal, nombre d'identifiants distincts, charge bus estimée par canal (bits estimés / (bitrate × durée), formule d'estimation laissée au builder, documentée), source de temps par canal.
- Trames perdues par canal (somme des marqueurs de trou) et nombre de trous ; mise en évidence si non nul.
- Signale clairement un fichier récupéré (`recovered`, octets ignorés).
- Option `--json` : choix du builder, non requis.

`demo` reste inchangé côté utilisateur.

### 5.6 App Tauri

[demo.rs](../../../app/src-tauri/src/demo.rs) est adapté à la nouvelle API d'`Acquisition` sans changement visible ; les commandes `get_stats` / `start_generator` / `stop_generator` gardent leur contrat.

## 6. Tests

- **`logio`** : aller-retour exact sur tous les types de trames (classique 0–8 o, FD toutes longueurs valides ± BRS/ESI, remote DLC 0–8, erreur, Rx/Tx, ID standard/étendu limites, canaux) ; fichier tronqué à n'importe quel octet → lecture en mode récupéré de tous les blocs complets ; CRC faux dans le dernier bloc → bloc ignoré ; CRC faux au milieu avec pied valide → erreur ; mauvaise magic / version → erreur ; marqueurs de trou relus à l'identique, découpage d'un trou > `u32::MAX`, `total_lost` cohérent.
- **`engine`** : lots émis par taille et par âge ; lot partiel émis à l'arrêt ; `first_frame_index` exact ; deux abonnés reçoivent les mêmes lots ; abonné lent → pertes comptées sur le bon canal, l'autre abonné n'est pas affecté, l'acquisition continue ; abonné lâché → retiré ; historique borné et ordonné ; offset de temps appliqué ; `Recorder` qui se termine quand toutes ses sources s'arrêtent ; `Recorder` avec une file minuscule (pertes forcées) → fichier contenant des marqueurs dont la somme égale les pertes comptées par le `Tap`, et trames + pertes = trames émises, par canal.
- **Test de charge** (`crates/engine/tests/` ou `crates/cli/tests/`, au choix du builder) : 2 canaux × 9 000 trames/s → `Recorder` → fichier → relecture ; vérifie, par canal, que la suite des compteurs est **exactement** 0, 1, 2, … n−1 (aucun trou, doublon ni désordre), que n = nombre émis, et que les pertes valent 0. Durée par défaut **10 s** (CI) ; variable d'environnement `BUSGENIUS_LOAD_SECS` pour la lancer 3 600 s à la main, en `--release`.
- **CLI** : `record` court puis `info` sur le fichier produit ; `info` sur un fichier tronqué annonce la récupération.

## 7. Laissé au builder

- Noms exacts des types et forme fine des API (dans l'esprit de §5).
- Structure interne de l'historique, choix entre `recent` en trames ou en lots.
- Taille des files des abonnés (suggestion : ≥ 1 s de lots, soit ~100–400 lots).
- Formule d'estimation de la charge bus dans `info`.
- Emplacement du test de charge, gestion de Ctrl+C (crate `ctrlc` acceptable).
- Rédaction d'un ADR détaillé `docs/adr/0001-format-natif.md` reprenant §5.4 (souhaité, le format est la première chose figée).

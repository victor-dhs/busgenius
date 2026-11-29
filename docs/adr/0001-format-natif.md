# ADR-0001 — Format de log natif `.bglog` v1

| Champ | Valeur |
|---|---|
| Statut | Accepté |
| Date | 2026-11-30 |

## Contexte

[ADR-006](../../PERIMETRE_MVP.md#3-décisions-darchitecture-structurantes) impose un format natif simple : fichier binaire append-only, découpé en blocs, avec un index temps → offset ; l'interopérabilité passe par l'import/export, pas par le format natif. L'exigence F-LOG-01 demande un enregistrement sans trame perdue pendant 1 h à 2 × 1 Mbit/s à 100 % de charge. Les horodatages suivent [ADR-009](../../PERIMETRE_MVP.md#3-décisions-darchitecture-structurantes) : µs relatives à un t0 de session commun, avec la qualité de la base de temps de chaque canal.

Le format est la première chose figée du projet : il doit survivre à un arrêt brutal (crash, coupure de courant), permettre un aller-retour exact de toute `CanFrame` valide et rester lisible par un outil tiers à partir de cette seule description. La spécification de travail est `docs/superpowers/specs/2026-11-29-m1-acquisition-enregistrement-design.md` §5.4 ; cet ADR décrit le format **tel qu'implémenté** dans `crates/logio`.

## Décision

Le format est un fichier binaire **little-endian**, extension `.bglog`, en trois parties : en-tête, blocs, puis index + pied (absents si l'écriture a été interrompue).

### En-tête de fichier

| Champ | Type | Détail |
|---|---|---|
| magic | 8 o | `BGLOG\0\r\n` (le `\r\n` détecte une corruption en mode texte) |
| version | u16 | `1` ; toute autre valeur est refusée (`UnsupportedVersion`) |
| header_len | u32 | longueur totale de l'en-tête (magic compris) ; minimum 23 o ; les octets au-delà des champs connus sont ignorés, ce qui permet d'étendre l'en-tête |
| start_unix_us | i64 | heure murale UTC du début de session (t0), en µs depuis l'époque Unix |
| channel_count | u8 | au plus 255 ; suivi d'une entrée par canal |
| ↳ channel | u8 | numéro de canal |
| ↳ bitrate | u32 | bit/s nominal |
| ↳ data_bitrate | u32 | 0 si CAN classique |
| ↳ timestamp_source | u8 | `0` matériel, `1` hôte monotone, `2` hôte grossier (ms) ; une autre valeur est une erreur de lecture |
| ↳ name | u8 + UTF-8 | libellé (ex. `virtual:0`), 255 o au plus ; un nom plus long est tronqué à une frontière de caractère à l'écriture |

Les horodatages des enregistrements sont en µs **relatifs à t0**. Le fichier est créé en exclusivité (`create_new`) : un fichier existant n'est jamais écrasé.

### Bloc

Un bloc est autonome ; son en-tête fait 40 o.

| Champ | Type | Détail |
|---|---|---|
| magic | 4 o | `CHNK` |
| seq | u32 | numéro du bloc, à partir de 0 |
| record_count | u32 | trames + marqueurs de trou |
| frame_count | u32 | trames seules |
| payload_len | u32 | octets d'enregistrements qui suivent |
| ts_min, ts_max | u64, u64 | bornes des horodatages du bloc, **marqueurs de trou compris** |
| crc32 | u32 | CRC-32/ISO-HDLC (voir ci-dessous) de l'en-tête de bloc (les 36 premiers octets, hors ce champ) **et** du payload |
| payload | | `record_count` enregistrements |

**CRC.** Partout dans le format, « CRC32 » désigne CRC-32/ISO-HDLC (IEEE 802.3, celui de zlib) : polynôme `0x04C11DB7` en représentation réfléchie, valeur initiale `0xFFFFFFFF`, XOR final `0xFFFFFFFF`, tel que calculé par `crc32fast`. Il est stocké en little-endian.

**Règle de fermeture.** Un bloc est écrit en une seule opération (`write_all` puis `flush`) quand, après l'ajout d'un enregistrement (trame ou marqueur de trou), son payload atteint **64 Kio** (65 536 o) ou son âge atteint **1 s**, l'âge étant compté depuis son premier enregistrement. `LogWriter::poll()` applique aussi la limite d'âge : un trafic faible ne reste donc pas en mémoire. Un bloc vide n'est jamais écrit. Les limites sont configurables (`ChunkLimits`), les valeurs ci-dessus étant celles par défaut.

### Enregistrement de trame

15 o + données (23 o pour une trame classique de 8 o).

| Champ | Type | Détail |
|---|---|---|
| timestamp_us | u64 | |
| id | u32 | bits 0–28 : identifiant, bit 31 : identifiant étendu ; bits 29–30 réservés (0) |
| channel | u8 | |
| flags | u8 | bit 0 FD, bit 1 BRS, bit 2 ESI, bit 3 RTR, bit 4 ERROR, bit 5 réservé (0), bit 6 trou, bit 7 direction (`1` = Tx) |
| len | u8 | longueur des données ; pour une trame remote : le DLC demandé, sans données |
| data | `len` o | absent pour les trames remote et erreur |

#### Règles de décodage

Un lecteur tiers doit refuser (erreur de lecture) tout enregistrement qui viole l'une de ces règles ; c'est ce que fait `decode_event`. Un enregistrement dont le bit 6 (trou) de `flags` est à 1 suit uniquement les règles du marqueur de trou ci-dessous ; pour les autres :

- Le bit 5 de `flags` est 0, et les bits 29–30 de `id` sont 0 (réservés).
- Identifiant standard (bit 31 de `id` à 0) : `id` ≤ `0x7FF`. Identifiant étendu (bit 31 à 1) : bits 0–28 ≤ `0x1FFF_FFFF`.
- BRS (bit 1) et ESI (bit 2) ne sont admis qu'avec FD (bit 0).
- Trame classique (ni FD, ni RTR, ni ERROR) : `len` ≤ 8, puis `len` octets de données.
- Trame FD : `len` ∈ {0–8, 12, 16, 20, 24, 32, 48, 64}, puis `len` octets de données.
- Trame remote (RTR) : jamais combinée avec FD, BRS, ESI ni ERROR ; `len` est le DLC demandé, ≤ 8, et aucun octet de données ne suit.
- Trame erreur (ERROR) : `id` = 0 (donc pas de bit étendu), `len` = 0, aucun autre flag de protocole (bits 0–3 à 0) ; aucun octet de données ne suit. Le bit direction (bit 7) reste libre.
- Le bit 7 (direction) est libre pour les trames : `1` = Tx, `0` = Rx.

### Marqueur de trou

Même gabarit de 15 o, sans données : `flags` = `0x40` exactement (bit 6, aucun autre bit), `id` = nombre de trames perdues (`u32` ; un trou plus grand est découpé en plusieurs marqueurs, un trou de 0 n'écrit rien), `channel` = canal concerné, `timestamp_us` = position du trou, `len` = 0. Le lecteur l'expose comme un événement distinct (`LogEvent::Gap`), jamais comme une trame.

### Aller-retour exact

Toute `CanFrame` valide écrite puis relue est strictement égale (`==`) à l'originale. Le décodage passe par les constructeurs de `core`, qui garantissent les invariants : un enregistrement incohérent (bit réservé, identifiant hors plage, flags impossibles, longueur FD invalide, trame erreur ou remote avec d'autres flags, marqueur de trou avec d'autres flags ou des données) est une erreur de lecture, jamais une trame fabriquée.

### Index et pied

Écrits à la fermeture (`LogWriter::finish`).

- Index : `entry_count u32`, puis par bloc 28 o : `offset u64, ts_min u64, ts_max u64, frame_count u32`.
- Pied, de taille fixe (36 o) et **dernière** chose du fichier : magic `BGIDX\0\r\n`, `index_offset u64`, `total_frames u64`, `total_lost u64` (somme des marqueurs de trou), `crc32 u32` de l'index (CRC-32/ISO-HDLC). Les totaux du pied (`total_frames`, `total_lost`) ne sont **pas** protégés par un CRC : seul l'index l'est, et un lecteur qui doute des totaux peut les recalculer depuis l'index (`frame_count`) ou les enregistrements.

### Durabilité

- Chaque bloc fermé est écrit en entier puis vidé vers l'OS.
- `sync_data` est appelé **au plus une fois par seconde** : à la fermeture d'un bloc, si la dernière synchronisation date d'au moins 1 s ; sinon la synchronisation reste en attente (`unsynced`) et est honorée par un `poll()` ultérieur, une fois la seconde écoulée. Elle est systématique à `finish`. La perte maximale sur coupure de courant est donc d'environ 1 s.
- Après une erreur d'E/S (écriture ou synchronisation), le writer est **empoisonné** : il refuse toute opération suivante, y compris `finish`, et n'écrit ni index ni pied. Le fichier garde la forme d'un crash (blocs fermés seulement), récupérable par parcours, et un bloc partiel n'est jamais suivi d'un index aux offsets faux. Abandonner le writer sans `finish` produit le même état.

### Lecture et récupération

- `LogReader::open(path)` lit l'en-tête, puis le pied. Pied valide (magic, position, CRC de l'index, cohérence) : l'index est utilisé tel quel.
- Pied ou index absent ou invalide : **mode récupéré**. Parcours séquentiel des blocs depuis la fin de l'en-tête, arrêt au premier bloc tronqué, de magic faux, de CRC faux, ou dont les enregistrements ne se décodent pas ou ne correspondent pas à son en-tête (nombre de trames, taille du payload). L'index et les totaux sont reconstruits en mémoire ; le lecteur expose `recovered() == true` et `ignored_bytes()`, le nombre d'octets inutilisables en fin de fichier. Le fichier n'est **pas** modifié.
- Un bloc corrompu au milieu d'un fichier à pied valide n'est pas détecté à l'ouverture : `events()` retourne `Err(Corrupt)` en l'atteignant, puis s'arrête. Il n'y a ni saut silencieux ni trame erronée.
- Un fichier dont les 8 premiers octets ne sont pas le magic (y compris plus court) donne `BadMagic` ; un magic correct suivi d'un en-tête tronqué ou incohérent donne `Corrupt`.

### Écarts entre la spécification §5.4 et le code

La spécification est reprise telle quelle ; le code la précise ou l'étend sur ces points, à lire comme la référence :

1. Les bornes `ts_min`/`ts_max` du bloc et de l'index incluent les marqueurs de trou (la spécification ne parlait que des trames).
2. La fermeture d'un bloc par l'âge est évaluée après chaque ajout et par `poll()`, depuis le premier enregistrement du bloc (trame ou marqueur), et non depuis la première trame.
3. La synchronisation est reportée, et non perdue, quand elle tombe moins d'une seconde après la précédente ; elle est rattrapée par `poll()` ou `finish`.
4. Le writer empoisonné après erreur d'E/S, la validation stricte des bits réservés (bits 29–30 de `id`, bit 5 de `flags`), la troncature des noms de canal à 255 o et l'extensibilité de l'en-tête (octets inconnus ignorés) sont des précisions absentes de la spécification.
5. Le format ne contient aucun champ de compression ni d'extension par bloc ; aucun écart de structure (tailles, magics, ordre des champs) n'a été trouvé par ailleurs : en-tête de bloc 40 o, entrée d'index 28 o, pied 36 o, enregistrement 15 o + données.

## Conséquences

- **Récupération.** Un enregistrement interrompu reste lisible jusqu'au dernier bloc complet, avec au plus environ 1 s de perte en cas de coupure de courant. Le mode récupéré est signalé (`Recovered: yes` dans `busgenius info`) et ne modifie jamais le fichier.
- **Marqueurs de trou.** Une perte en amont (file saturée) est tracée dans le fichier, par canal et à sa position temporelle, et totalisée dans le pied : l'absence de trame perdue est vérifiable (`Lost: 0`), pas seulement supposée.
- **Pas de compression.** Environ 23 o par trame classique de 8 o, soit ~2,3 Mo/s à 100 000 trames/s ; l'écriture reste simple, séquentielle et sans coût CPU notable. La taille des fichiers est le prix de ce choix ; une compression par bloc pourrait être ajoutée plus tard via une nouvelle version du format.
- **Ordre d'arrivée.** Les enregistrements sont écrits dans l'ordre de réception des lots, **pas dans l'ordre chronologique entre canaux** : avec plusieurs canaux, l'horodatage n'est pas monotone d'un bloc à l'autre et même à l'intérieur d'un bloc. D'où `ts_min`/`ts_max` par bloc ; un lecteur qui veut un ordre chronologique global doit fusionner les canaux par horodatage.
- **Évolution.** `version` et `header_len` permettent d'étendre le format ; une version inconnue est refusée explicitement. L'import ASC/BLF/TRC et l'export ASC/CSV (M7) s'appuient sur ce format sans le modifier.
- **À surveiller.** Le test de charge d'une heure (hors CI) valide F-LOG-01 ; les performances d'écriture sur disque lent ; la taille des fichiers pour de longues sessions.

## Évolutions prévues

Le format v1 ne sait pas représenter l'état du bus, le détail des erreurs (F-CON-05) ni les débordements du pilote (F-TRC-06) : les seuls événements d'enregistrement sont la trame (dont la trame erreur sans détail) et le marqueur de trou. Ces enregistrements viendront avec un **format v2** (champ `version` = 2). Un lecteur v2 devra continuer à lire les fichiers v1.

## Alternatives écartées

- **Journal de trames brut sans blocs ni CRC** — plus simple, mais une corruption ou une troncature est indétectable et il n'y a pas d'accès rapide par temps.
- **Compression par bloc (zstd, lz4)** — gain de place réel, mais ajoute une dépendance et du CPU dans le chemin d'écriture critique ; reporté, le champ `version` permettant de l'introduire.
- **MF4 / BLF en natif** — formats complexes ou propriétaires ; écartés par ADR-006, l'interopérabilité passe par l'import/export.
- **Base embarquée (SQLite)** — surcoût d'écriture et de transaction à 100 % de charge bus, et pas de forme de crash aussi simple à récupérer.

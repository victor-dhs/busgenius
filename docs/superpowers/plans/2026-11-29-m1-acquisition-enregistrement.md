# M1 étape 1 — Acquisition par lots, format natif, `record` / `info` — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Faire passer les trames du bus virtuel dans la chaîne acquisition par lots → fan-out → enregistreur → fichier `.bglog` récupérable après crash, avec `busgenius record` / `info` et un test de charge 2 × 9 000 trames/s sans perte.

**Architecture:** `core` gagne `TimestampSource` et l'ESI. `logio` implémente le format natif v1 (encodage d'enregistrements, écrivain par blocs avec CRC, lecteur avec mode récupéré). `engine` remplace le comptage par des lots `Arc<[CanFrame]>` distribués à des `Tap` bornés, garde un historique récent, et ajoute un `Recorder` qui écrit les lots et des marqueurs de trou. La CLI assemble le tout sur des bus virtuels à époque commune.

**Tech Stack:** Rust 2024, `crossbeam-channel`, `thiserror`, `crc32fast` (nouveau), `ctrlc` (nouveau, CLI), `tempfile` (nouveau, dev), `clap`, `anyhow`.

**Spec:** [docs/superpowers/specs/2026-11-29-m1-acquisition-enregistrement-design.md](../specs/2026-11-29-m1-acquisition-enregistrement-design.md) — à lire avant toute tâche ; le format exact (§5.4) y est défini champ par champ.

## Global Constraints

- Édition 2024, `rust-version = "1.85"`, `unsafe_code = deny`, `missing_docs = warn` : toute API publique est documentée.
- Doit passer : `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Tests d'intégration dans `crates/<crate>/tests/*.rs`, style des tests existants (fonctions `#[test]` nommées en phrase, helpers locaux).
- Nouvelles dépendances autorisées uniquement : `crc32fast`, `ctrlc`, `tempfile` (dev). Les déclarer dans `[workspace.dependencies]` de `Cargo.toml` racine, ainsi que `busgenius-logio = { path = "crates/logio" }`.
- Little-endian partout dans le fichier ; extension `.bglog`.
- Valeurs par défaut fixées par la spec : lot 256 trames / 10 ms ; historique 100 000 trames ; bloc 64 Kio / 1 s ; `sync_data` ≤ 1 fois par seconde ; envoi final d'un lot ≤ 1 s ; test de charge 10 s par défaut, `BUSGENIUS_LOAD_SECS` pour plus.
- Jamais de perte silencieuse : toute trame jetée est comptée.
- Code et commentaires en anglais (comme l'existant) ; docs `docs/` en français.
- Le dossier n'est pas encore un dépôt git : les étapes « Commit » ne s'appliquent que si `git init` a été fait ; sinon les sauter.

## Review Focus

1. **Fichier de sortie déjà existant** : `record -o` sur un fichier existant doit refuser (pas d'écrasement silencieux d'une heure de mesure) → `LogWriter::create` utilise `File::create_new` ; test dans la Tâche 3 et la Tâche 9.
2. **Trafic très faible** (1 trame puis plus rien) : le bloc doit quand même être fermé sur disque après 1 s, sinon un crash perd plus que promis → `LogWriter::poll` ; test dans la Tâche 3.
3. **Enregistrement vide** (0 trame) : fichier valide, `info` affiche 0 trame sans paniquer → tests Tâches 3 et 10.
4. **Fichier qui n'est pas un `.bglog`** (texte, vide, tronqué dans l'en-tête) : `info` sort en erreur lisible, sans panique → tests Tâches 4 et 10.
5. **Horodatages non monotones entre canaux** dans un même bloc : `ts_min`/`ts_max` d'index corrects → test Tâche 3.

---

### Task 1: `core` — source de temps et ESI

**Files:**
- Create: `crates/core/src/timestamp.rs`
- Modify: `crates/core/src/lib.rs`, `crates/core/src/frame.rs`, `crates/core/src/error.rs`
- Test: `crates/core/tests/frame.rs`, `crates/core/tests/timestamp.rs`

**Interfaces:**
- Produces:
  - `pub enum TimestampSource { Hardware = 0, HostMonotonic = 1, HostCoarse = 2 }` (`#[repr(u8)]`, `Debug, Clone, Copy, PartialEq, Eq, Default` = `Hardware`), `TimestampSource::to_u8(self) -> u8`, `TimestampSource::from_u8(u8) -> Option<Self>`.
  - `CanFrame::with_esi(self, esi: bool) -> Result<CanFrame, FrameError>` ; `FrameError::EsiWithoutFd` si la trame n'est pas FD.
  - `CanFrame::is_esi(&self) -> bool`.

- [ ] **Step 1: Write the failing tests**

```rust
// crates/core/tests/frame.rs
#[test]
fn esi_can_be_set_on_an_fd_frame() {
    let id = CanId::standard(0x10).unwrap();
    let frame = CanFrame::fd(id, &[0; 12], true).unwrap().with_esi(true).unwrap();
    assert!(frame.is_esi());
    assert!(frame.flags().contains(FrameFlags::ESI | FrameFlags::BRS | FrameFlags::FD));
    assert!(!frame.with_esi(false).unwrap().is_esi());
}

#[test]
fn esi_is_rejected_on_a_classic_frame() {
    let frame = CanFrame::classic(CanId::standard(0x10).unwrap(), &[1]).unwrap();
    assert_eq!(frame.with_esi(true), Err(FrameError::EsiWithoutFd));
}

// crates/core/tests/timestamp.rs
#[test]
fn timestamp_source_round_trips_through_u8() {
    for source in [TimestampSource::Hardware, TimestampSource::HostMonotonic, TimestampSource::HostCoarse] {
        assert_eq!(TimestampSource::from_u8(source.to_u8()), Some(source));
    }
    assert_eq!(TimestampSource::Hardware.to_u8(), 0);
    assert_eq!(TimestampSource::HostCoarse.to_u8(), 2);
    assert_eq!(TimestampSource::from_u8(3), None);
}
```

- [ ] **Step 2: Run** `cargo test -p busgenius-core` — Expected: FAIL (`with_esi`, `TimestampSource` introuvables).
- [ ] **Step 3: Implement** les éléments de *Produces* ; exporter `TimestampSource` depuis `lib.rs`. Doc de `TimestampSource` : qualité de la base de temps, ADR-009.
- [ ] **Step 4: Run** `cargo test -p busgenius-core` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): add TimestampSource and ESI flag setter`

---

### Task 2: `logio` — encodage des enregistrements

**Files:**
- Create: `crates/logio/src/record.rs`, `crates/logio/src/error.rs`, `crates/logio/src/event.rs`
- Modify: `crates/logio/src/lib.rs`, `crates/logio/Cargo.toml` (`thiserror`)
- Test: `crates/logio/tests/record.rs`

**Interfaces:**
- Consumes: `CanFrame` constructeurs + `with_esi` (Tâche 1).
- Produces:
  - `pub enum LogEvent { Frame(CanFrame), Gap { channel: u8, timestamp_us: u64, lost: u32 } }` (`Debug, Clone, Copy, PartialEq, Eq`).
  - `pub enum LogError` (thiserror) : `Io(#[from] std::io::Error)`, `BadMagic`, `UnsupportedVersion(u16)`, `Corrupt { offset: u64, reason: &'static str }`, `AlreadyExists(PathBuf)`.
  - `pub fn encode_event(event: &LogEvent, out: &mut Vec<u8>)` et `pub fn decode_event(bytes: &[u8]) -> Result<(LogEvent, usize), &'static str>` (renvoie l'événement et le nombre d'octets consommés ; l'erreur est la raison, convertie en `Corrupt` par l'appelant). Exportés depuis `lib.rs` (le lecteur et les tests en ont besoin).
  - Constantes `RECORD_HEADER_LEN: usize = 15`, `FLAG_DIRECTION_TX: u8 = 1 << 7`, `FLAG_GAP: u8 = 1 << 6`.
- Layout : spec §5.4 « Enregistrement de trame » et « Marqueur de trou ». Bits 0–4 de `flags` = `FrameFlags::bits()`. Décodage via constructeurs : `ERROR` → `CanFrame::error(channel)` (id doit valoir 0, len 0) ; `RTR` → `remote(id, len)` ; `FD` → `fd(id, data, BRS)` puis `with_esi` ; sinon `classic`. Puis `with_timestamp_us`, `with_channel`, `with_direction`. Toute combinaison impossible (GAP avec un autre bit, RTR+FD, BRS/ESI sans FD, ERROR avec id ≠ 0, bits 5 réservé, octets manquants) → `Err`.

- [ ] **Step 1: Write the failing tests**

```rust
fn round_trip(event: LogEvent) {
    let mut buf = Vec::new();
    encode_event(&event, &mut buf);
    let (decoded, used) = decode_event(&buf).unwrap();
    assert_eq!(decoded, event);
    assert_eq!(used, buf.len());
}

#[test]
fn every_kind_of_frame_round_trips_exactly() {
    let std_max = CanId::standard(0x7FF).unwrap();
    let ext_max = CanId::extended(0x1FFF_FFFF).unwrap();
    for len in 0..=8 { round_trip(LogEvent::Frame(CanFrame::classic(std_max, &vec![0xA5; len]).unwrap().with_timestamp_us(u64::MAX).with_channel(3))); }
    for len in [0, 1, 8, 12, 16, 20, 24, 32, 48, 64] {
        for (brs, esi) in [(false, false), (true, false), (true, true), (false, true)] {
            round_trip(LogEvent::Frame(CanFrame::fd(ext_max, &vec![7; len], brs).unwrap().with_esi(esi).unwrap().with_direction(Direction::Tx)));
        }
    }
    for dlc in 0..=8 { round_trip(LogEvent::Frame(CanFrame::remote(ext_max, dlc).unwrap())); }
    round_trip(LogEvent::Frame(CanFrame::error(5).with_timestamp_us(42)));
}

#[test]
fn classic_eight_byte_frame_takes_23_bytes() {
    let mut buf = Vec::new();
    encode_event(&LogEvent::Frame(CanFrame::classic(CanId::standard(1).unwrap(), &[0; 8]).unwrap()), &mut buf);
    assert_eq!(buf.len(), 23);
}

#[test]
fn gap_marker_round_trips() {
    round_trip(LogEvent::Gap { channel: 1, timestamp_us: 123_456, lost: u32::MAX });
}

#[test]
fn inconsistent_records_are_rejected() {
    let mut buf = Vec::new();
    encode_event(&LogEvent::Frame(CanFrame::classic(CanId::standard(1).unwrap(), &[1, 2]).unwrap()), &mut buf);
    assert!(decode_event(&buf[..buf.len() - 1]).is_err()); // truncated data
    let mut rtr_fd = buf.clone(); rtr_fd[13] = 0b1001; // FD | RTR
    assert!(decode_event(&rtr_fd).is_err());
    let mut gap_plus = buf.clone(); gap_plus[13] = FLAG_GAP | 1;
    assert!(decode_event(&gap_plus).is_err());
    let mut fd_bad_len = buf.clone(); fd_bad_len[13] = 1; fd_bad_len[14] = 9; // FD, 9 bytes
    assert!(decode_event(&fd_bad_len).is_err());
}
```

(Offset 13 = `flags`, 14 = `len` : 8 o timestamp + 4 o id + 1 o canal.)

- [ ] **Step 2: Run** `cargo test -p busgenius-logio --test record` — Expected: FAIL (symboles absents).
- [ ] **Step 3: Implement** `record.rs`, `event.rs`, `error.rs` selon *Produces*.
- [ ] **Step 4: Run** `cargo test -p busgenius-logio --test record` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(logio): encode and decode native log records`

---

### Task 3: `logio` — écrivain, en-tête, blocs, index, lecture nominale

**Files:**
- Create: `crates/logio/src/header.rs`, `crates/logio/src/writer.rs`, `crates/logio/src/reader.rs`, `crates/logio/src/chunk.rs` (constantes et en-tête de bloc partagés)
- Modify: `crates/logio/src/lib.rs`, `crates/logio/Cargo.toml` (`crc32fast`, dev `tempfile`), `Cargo.toml` racine
- Test: `crates/logio/tests/writer_reader.rs`

**Interfaces:**
- Consumes: `encode_event`/`decode_event`, `LogEvent`, `LogError` (Tâche 2) ; `TimestampSource` (Tâche 1).
- Produces:
  - `pub struct ChannelInfo { pub channel: u8, pub bitrate: u32, pub data_bitrate: u32, pub timestamp_source: TimestampSource, pub name: String }`
  - `pub struct LogHeader { pub start_unix_us: i64, pub channels: Vec<ChannelInfo> }` — magic `BGLOG\0\r\n`, version `1`, `header_len` ; `name` tronqué à 255 octets sur une frontière UTF-8.
  - `pub struct ChunkLimits { pub max_payload_bytes: usize, pub max_age: Duration }`, `Default` = 64 Kio / 1 s.
  - `pub struct LogWriter` : `create(path: &Path, header: &LogHeader) -> Result<Self, LogError>` (échoue en `AlreadyExists` si le fichier existe), `create_with_limits(path, header, limits)`, `write(&mut self, event: &LogEvent) -> Result<(), LogError>`, `write_gap(&mut self, channel: u8, timestamp_us: u64, lost: u64) -> Result<(), LogError>` (découpe en marqueurs ≤ `u32::MAX`), `poll(&mut self) -> Result<(), LogError>` (ferme le bloc courant s'il est non vide et plus vieux que `max_age`), `finish(self) -> Result<WriteSummary, LogError>`.
  - `pub struct WriteSummary { pub frames: u64, pub lost: u64, pub chunks: u32, pub bytes: u64 }`.
  - `pub struct ChunkInfo { pub offset: u64, pub ts_min: u64, pub ts_max: u64, pub frame_count: u32 }`.
  - `pub struct LogReader` : `open(path: &Path) -> Result<Self, LogError>`, `header(&self) -> &LogHeader`, `chunks(&self) -> &[ChunkInfo]`, `recovered(&self) -> bool`, `ignored_bytes(&self) -> u64`, `total_frames(&self) -> u64`, `total_lost(&self) -> u64`, `events(&self) -> impl Iterator<Item = Result<LogEvent, LogError>> + '_`, `frames(&self) -> impl Iterator<Item = Result<CanFrame, LogError>> + '_`.
- Blocs, index et pied : exactement spec §5.4 (y compris `record_count` et `frame_count`, CRC de l'en-tête de bloc hors champ CRC + payload, `total_lost` dans le pied). Fermeture d'un bloc : `write_all` puis `flush` ; `sync_data` si le dernier date de ≥ 1 s ; `finish` ferme le bloc courant, écrit index + pied, `sync_data`. Dans cette tâche, `open` ne gère que le cas pied valide (sinon `Corrupt`) ; la récupération est la Tâche 4. `LogWriter` n'écrit **rien** dans son `Drop` (pas d'index ni de pied) : un drop sans `finish` simule un crash, ce que la Tâche 4 teste.

- [ ] **Step 1: Write the failing tests** (helper `header()` avec 2 canaux, `tempfile::tempdir()`)

```rust
#[test]
fn written_events_are_read_back_in_order() { /* 10 000 trames alternant canal 0/1 + 1 Gap ; finish ; open ; events() == entrées ; !recovered() ; total_frames()==10_000 ; total_lost()==gap */ }

#[test]
fn header_is_read_back_exactly() { /* start_unix_us négatif et positif, data_bitrate 0 et 2_000_000, HostCoarse, nom UTF-8 */ }

#[test]
fn chunks_close_at_64_kib() { /* 10 000 trames classiques 8 o (23 o) → chunks().len() == ceil(230_000 / 65_536) au plus près ; chaque frame_count > 0 */ }

#[test]
fn chunk_index_bounds_follow_non_monotonic_timestamps() {
    // canal 0 ts 1000, canal 1 ts 500, canal 0 ts 1500 dans un même bloc
    // → chunks()[0].ts_min == 500 && ts_max == 1500
}

#[test]
fn low_traffic_chunk_is_flushed_after_max_age() {
    // limits max_age = 50 ms ; write 1 trame ; sleep 80 ms ; poll() ;
    // sans finish : la taille du fichier sur disque > longueur de l'en-tête
}

#[test]
fn empty_recording_is_valid() { /* finish sans événement ; open ; chunks() vide ; total_frames()==0 */ }

#[test]
fn large_gap_is_split_into_u32_markers() { /* write_gap(0, 10, u32::MAX as u64 + 5) → 2 Gap, total_lost()==u32::MAX+5 */ }

#[test]
fn existing_file_is_not_overwritten() { /* fichier existant → Err(LogError::AlreadyExists(_)) et contenu inchangé */ }
```

Le builder écrit les corps à partir des commentaires ; les assertions listées sont obligatoires.

- [ ] **Step 2: Run** `cargo test -p busgenius-logio --test writer_reader` — Expected: FAIL.
- [ ] **Step 3: Implement** `header.rs`, `chunk.rs`, `writer.rs`, `reader.rs` selon *Produces*. Le lecteur lit les blocs à la demande (`BufReader` + `seek` par `ChunkInfo::offset`), sans charger tout le fichier.
- [ ] **Step 4: Run** `cargo test -p busgenius-logio` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(logio): native log writer and reader`

---

### Task 4: `logio` — mode récupéré et corruption

**Files:**
- Modify: `crates/logio/src/reader.rs`
- Test: `crates/logio/tests/recovery.rs`

**Interfaces:**
- Consumes: `LogWriter`, `LogReader` (Tâche 3).
- Produces: `LogReader::open` qui, si le pied est absent ou invalide, parcourt les blocs depuis la fin de l'en-tête, s'arrête au premier bloc incomplet ou de CRC faux, reconstruit `chunks()` et les totaux, met `recovered() == true` et `ignored_bytes()` = taille du fichier − fin du dernier bloc valide. Ne modifie jamais le fichier.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn truncated_file_is_recovered_at_every_cut() {
    // écrire ~5 blocs (limits max_payload_bytes = 1024) puis finish ; lire les octets ;
    // pour chaque longueur de coupure L entre la fin de l'en-tête et len-1 (pas de 1 ; ou pas de 7 si trop lent) :
    //   écrire le préfixe dans un autre fichier, open() → Ok, recovered()==true,
    //   frames() == préfixe exact des trames des blocs entièrement contenus,
    //   ignored_bytes() == L - fin_du_dernier_bloc_complet
}

#[test]
fn file_killed_before_finish_is_recovered() { /* writer avec max_age 0 : write + poll, puis drop sans finish → recovered, toutes les trames écrites présentes */ }

#[test]
fn bad_crc_in_last_chunk_drops_only_that_chunk() { /* fichier sans pied, inverser un octet du dernier payload → chunks().len() == n-1 */ }

#[test]
fn bad_crc_in_middle_with_valid_footer_is_an_error() { /* finish puis corrompre le bloc 1 → open Ok mais events() rend Err(Corrupt{..}) au bloc 1 (ou open Err) ; jamais de trame fausse */ }

#[test]
fn non_log_files_are_rejected() {
    // fichier vide, "hello world\n", 5 premiers octets de la magic → Err(LogError::BadMagic) ou Corrupt, sans panique
    // magic correcte + version 2 → Err(LogError::UnsupportedVersion(2))
}
```

- [ ] **Step 2: Run** `cargo test -p busgenius-logio --test recovery` — Expected: FAIL.
- [ ] **Step 3: Implement** le mode récupéré dans `reader.rs`.
- [ ] **Step 4: Run** `cargo test -p busgenius-logio` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(logio): recover logs without index`

---

### Task 5: `drivers` — époque commune et contrat d'horodatage

**Files:**
- Modify: `crates/drivers/src/virtual_bus.rs`, `crates/drivers/src/interface.rs` (doc de `recv`)
- Test: `crates/drivers/tests/virtual_bus.rs`

**Interfaces:**
- Produces: `VirtualBus::with_epoch(epoch: Instant) -> VirtualBus` (`new()` = `with_epoch(Instant::now())`).
- Doc de `CanInterface::recv` : horodatage en µs, monotone, sur l'origine propre du driver, rebouclages matériels déjà dépliés ; la conversion vers le t0 de session est faite par l'acquisition (spec §5.1 « Base de temps »).

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn buses_sharing_an_epoch_share_their_time_base() {
    let epoch = Instant::now() - Duration::from_secs(10);
    let (a, b) = (VirtualBus::with_epoch(epoch), VirtualBus::with_epoch(epoch));
    // un émetteur + un récepteur sur chaque bus ; envoyer sur a puis sur b
    // → les deux timestamps reçus sont ≥ 10_000_000 et |ts_b - ts_a| < 1_000_000
}
```

- [ ] **Step 2: Run** `cargo test -p busgenius-drivers` — Expected: FAIL.
- [ ] **Step 3: Implement** `with_epoch` et la doc.
- [ ] **Step 4: Run** `cargo test -p busgenius-drivers` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(drivers): virtual buses with a shared epoch`

---

### Task 6: `engine` — lots, `Tap`, fan-out, historique

**Files:**
- Create: `crates/engine/src/batch.rs`, `crates/engine/src/tap.rs`, `crates/engine/src/history.rs`
- Modify: `crates/engine/src/acquisition.rs`, `crates/engine/src/lib.rs`, `crates/engine/Cargo.toml` (`crossbeam-channel`)
- Test: `crates/engine/tests/acquisition.rs` (les tests existants doivent continuer à passer), `crates/engine/tests/fanout.rs`

**Interfaces:**
- Consumes: `TimestampSource` (Tâche 1).
- Produces:
  - `#[derive(Debug, Clone)] pub struct Batch { pub seq: u64, pub channel: u8, pub first_frame_index: u64, pub frames: Arc<[CanFrame]> }`.
  - `pub struct AcquisitionConfig { pub channel: u8, pub batch_max_frames: usize, pub batch_max_age: Duration, pub history_frames: usize, pub timestamp_source: TimestampSource, pub time_offset_us: i64 }`, `Default` = `0, 256, 10 ms, 100_000, Hardware, 0`.
  - `Acquisition::spawn(interface: Box<dyn CanInterface>) -> io::Result<Self>` (inchangé, config par défaut) et `Acquisition::spawn_with(interface, config: AcquisitionConfig) -> io::Result<Self>`.
  - `Acquisition::config(&self) -> &AcquisitionConfig`, `subscribe(&self, tap: &Tap)`, `recent(&self, max_frames: usize) -> Vec<CanFrame>` (les plus récentes, ordre de réception).
  - `AcquisitionStats` gagne `pub batches: u64`.
  - `#[derive(Clone)] pub struct Tap` : `Tap::bounded(capacity_batches: usize) -> (Tap, Receiver<Batch>)`, `losses(&self) -> Losses`.
  - `#[derive(Clone)] pub struct Losses` (ne détient **pas** de sender) : `lost(&self, channel: u8) -> u64`, `total(&self) -> u64`. Compteurs : `[AtomicU64; 256]` derrière un `Arc`.
  - Ré-export de `crossbeam_channel::Receiver` depuis `busgenius_engine` pour que la CLI n'ait pas à en dépendre.
- Comportement : spec §5.1 (formation des lots par taille/âge, y compris sur timeout de `recv` ; canal appliqué par `with_channel` ; horodatage = `ts + time_offset_us` saturé dans `[0, u64::MAX]` ; `try_send` + pertes par canal ; abonné déconnecté retiré ; dernier lot (même vide) à l'arrêt envoyé par `send_timeout(1 s)` à chaque abonné, compté perdu en cas d'échec ; senders lâchés à la fin du thread).

- [ ] **Step 1: Write the failing tests** (`crates/engine/tests/fanout.rs`)

```rust
#[test]
fn full_batches_are_emitted_at_batch_max_frames() { /* batch_max_frames 100, envoyer 1000 trames → au moins 9 lots de 100 frames reçus ; seq 0,1,2… ; first_frame_index == seq*100 */ }

#[test]
fn partial_batch_is_emitted_after_batch_max_age() { /* 3 trames, attendre ≤ 200 ms → un lot de 3 */ }

#[test]
fn final_batch_is_emitted_on_stop_even_when_empty() { /* 5 trames puis stop → la somme des frames reçues == 5 et dernier lot: first_frame_index + len == 5 ; puis recv → Disconnected */ }

#[test]
fn every_subscriber_gets_the_same_batches() { /* 2 taps → mêmes seq, Arc::ptr_eq sur frames */ }

#[test]
fn slow_subscriber_loses_counted_frames_without_slowing_others() {
    // tap lent capacity 1 jamais lu, tap rapide lu ; 10 000 trames, channel 3
    // → rapide reçoit 10 000 trames ; lent.losses().lost(3) == 10_000 - trames_restées_dans_sa_file ; lost(0) == 0
}

#[test]
fn dropped_subscriber_is_removed() { /* lâcher le receiver puis envoyer du trafic → aucune erreur, stats().errors == 0 */ }

#[test]
fn channel_and_time_offset_are_applied() { /* channel 7, time_offset_us -1_000 sur bus à époque -10 s → frames.channel()==7, ts ≈ ts_bus - 1000 ; offset -u64-grand → ts == 0 */ }

#[test]
fn recent_returns_the_latest_frames_in_order() { /* history_frames 1000, 5000 trames classiques avec compteur → recent(10) = 10 derniers compteurs croissants ; recent(1_000_000).len() ≤ 1000 + batch_max_frames */ }

#[test]
fn receiver_disconnects_when_all_acquisitions_stop() { /* 1 tap abonné à 2 acquisitions ; drop du Tap local ; stop des deux → recv() finit en Disconnected */ }
```

- [ ] **Step 2: Run** `cargo test -p busgenius-engine --test fanout` — Expected: FAIL.
- [ ] **Step 3: Implement** selon *Produces*. Historique : `VecDeque<Batch>` sous `Mutex`, on retire les lots les plus anciens tant que le total dépasse `history_frames`.
- [ ] **Step 4: Run** `cargo test -p busgenius-engine` puis `cargo build -p busgenius-app` — Expected: PASS / compile (l'app Tauri utilise toujours `Acquisition::spawn`).
- [ ] **Step 5: Commit** `feat(engine): batched acquisition with fan-out and history`

---

### Task 7: `engine` — `Recorder` et marqueurs de trou

**Files:**
- Create: `crates/engine/src/recorder.rs`
- Modify: `crates/engine/src/lib.rs`, `crates/engine/Cargo.toml` (`busgenius-logio`, dev `tempfile`)
- Test: `crates/engine/tests/recorder.rs`

**Interfaces:**
- Consumes: `Batch`, `Tap`, `Losses`, `Acquisition::spawn_with` (Tâche 6) ; `LogWriter`, `LogReader`, `LogEvent` (Tâches 3–4).
- Produces:
  - `pub struct Recorder` : `Recorder::spawn(writer: LogWriter, receiver: Receiver<Batch>) -> io::Result<Self>`, `stop(self) -> Result<RecordSummary, LogError>` (vide la file, ferme le fichier ; attend aussi la fin naturelle si les sources sont déjà déconnectées), `frames_written(&self) -> u64` (lecture en direct pour l'affichage).
  - `pub struct RecordSummary { pub channels: BTreeMap<u8, ChannelRecordSummary>, pub bytes: u64, pub duration_us: u64 }`, `pub struct ChannelRecordSummary { pub frames_written: u64, pub frames_lost: u64 }`.
- Comportement : boucle `recv_timeout(100 ms)` → `writer.poll()` ; détection des trous par `first_frame_index` (spec §5.3, premier lot d'un canal = point de départ) ; erreur d'écriture → arrêt du thread, erreur rendue par `stop`, les lots suivants ne sont plus lus (l'acquisition, elle, continue et compte les pertes).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn records_two_channels_into_a_readable_file() { /* 2 bus, 2 acquisitions (canaux 0,1), 1 tap, Recorder ; 2 000 trames par canal ; stop générateurs, attendre, stop acquisitions, recorder.stop() → summary frames_written 2000/2000, lost 0 ; LogReader : frames par canal == 2000, total_lost()==0 */ }

#[test]
fn lost_batches_become_gap_markers_that_add_up() {
    // Tap::bounded(1), recorder ralenti en ne le démarrant qu'après l'envoi de 5 000 trames sur 1 canal
    // → summary.frames_written + frames_lost == 5 000 ;
    //   somme des Gap.lost du fichier == frames_lost ;
    //   frames_lost == losses.lost(0)
}

#[test]
fn recorder_ends_when_sources_disconnect() { /* stop des acquisitions puis recorder.stop() retourne en < 2 s */ }
```

- [ ] **Step 2: Run** `cargo test -p busgenius-engine --test recorder` — Expected: FAIL.
- [ ] **Step 3: Implement** `recorder.rs` selon *Produces*.
- [ ] **Step 4: Run** `cargo test -p busgenius-engine` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(engine): recorder writing batches and gap markers`

---

### Task 8: `engine` — test de charge 2 × 9 000 trames/s

**Files:**
- Create: `crates/engine/tests/load.rs`

**Interfaces:**
- Consumes: tout ce qui précède ; `Generator::spawn(interface, rate_hz)` existant (charge utile = compteur `u64` LE).

- [ ] **Step 1: Write the test**

```rust
#[test]
fn two_channels_at_9000_fps_are_recorded_without_loss() {
    let secs: u64 = std::env::var("BUSGENIUS_LOAD_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    // époque commune, 2 bus, 2 générateurs à 9 000 Hz, 2 acquisitions (canaux 0,1), 1 Tap (capacité 400), Recorder
    // après secs : stop générateurs → attendre frames_rx == sent (≤ 5 s) → stop acquisitions → recorder.stop()
    // relire : pour chaque canal, la suite des compteurs (u64 LE des 8 octets) == 0..sent exactement
    // total_lost()==0, losses.total()==0, sent ≥ 0.9 * 9000 * secs pour chaque canal
}
```

- [ ] **Step 2: Run** `cargo test -p busgenius-engine --release --test load` — Expected: PASS (≈ 10 s).
- [ ] **Step 3: Si échec** : diagnostiquer (débit du générateur sous Windows, taille de la file) plutôt que d'assouplir les assertions de perte.
- [ ] **Step 4: Commit** `test(engine): 2 x 9000 fps recording load test`

---

### Task 9: `cli` — `busgenius record`

**Files:**
- Create: `crates/cli/src/record.rs`
- Modify: `crates/cli/src/main.rs`, `crates/cli/Cargo.toml` (`busgenius-core`, `busgenius-logio`, `ctrlc`)
- Test: `crates/cli/tests/record.rs` (dev `tempfile`)

**Interfaces:**
- Consumes: Tâches 5–7.
- Produces: sous-commande `record` :
  - `-o, --output <PATH>` (requis), `--channels <N>` (1..=8, défaut 2), `--rate <HZ>` (1..=1 000 000, défaut 9 000), `--duration <SECS>` (≥ 1, défaut 60), `--bitrate <BPS>` (défaut 1 000 000).
  - En-tête : `start_unix_us` = `SystemTime::now()` au moment de l'`Instant` d'époque ; un `ChannelInfo` par canal (`name = "virtual:<n>"`, `Hardware`).
  - Chaque seconde : une ligne par canal `[ 12s] ch0 rx 108000 | 9000 fps | lost 0`.
  - Ctrl+C (crate `ctrlc` → `AtomicBool`) : même chemin d'arrêt que la fin de durée.
  - Résumé : une ligne par canal `ch0: sent N, received N, written N, lost 0` puis `Summary: <total written> frames written to <path>`.
  - Code de sortie : `0` sans perte ; `2` si une trame a été perdue ; erreur `anyhow` (code 1) si le fichier existe déjà.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn record_writes_a_log_and_reports_no_loss() { /* record -o dir/a.bglog --duration 1 --rate 500 → succès, stdout contient "lost 0" et "Summary" ; LogReader::open ok, 2 canaux dans l'en-tête */ }

#[test]
fn record_refuses_to_overwrite_an_existing_file() { /* fichier existant → échec, contenu inchangé */ }

#[test]
fn record_rejects_zero_channels() { /* --channels 0 → échec */ }
```

- [ ] **Step 2: Run** `cargo test -p busgenius --test record` — Expected: FAIL.
- [ ] **Step 3: Implement** `record.rs`, branché dans `main.rs` ; `demo` inchangé.
- [ ] **Step 4: Run** `cargo test -p busgenius` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(cli): record command on the virtual bus`

---

### Task 10: `cli` — `busgenius info`

**Files:**
- Create: `crates/cli/src/info.rs`
- Modify: `crates/cli/src/main.rs`
- Test: `crates/cli/tests/info.rs`

**Interfaces:**
- Consumes: `LogReader` (Tâches 3–4) ; `record` (Tâche 9) pour fabriquer les fichiers de test.
- Produces: `busgenius info <PATH>` qui affiche, une info par ligne avec ces libellés :
  - `Format: bglog v1`, `Start: <date UTC RFC 3339>`, `Duration: <s.mmm> s`, `Frames: <n>`, `Lost: <n> (<k> gaps)`, `Recovered: no` ou `Recovered: yes (<n> bytes ignored)` ;
  - par canal : `ch<n> <name>: <frames> frames, <ids> ids, load <x.x> %, timestamps <hardware|host|host-coarse>`.
  - Durée = `max(ts_max) - min(ts_min)` des blocs (0 sans bloc). Charge = bits estimés / (bitrate × durée) ; estimation sans bit stuffing documentée dans le code (classique : 47 bits + 8 × len pour un ID standard, 67 + 8 × len pour un étendu ; FD : même formule, approximation). Date sans nouvelle dépendance (conversion jours → date civile écrite à la main, ou choix du builder justifié).
  - Fichier illisible : message `error: <path> is not a valid bglog file: <raison>` et code 1, sans panique.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn info_summarizes_a_recording() { /* record 1 s à 500 Hz puis info → stdout contient "Format: bglog v1", "Lost: 0", "Recovered: no", "ch0 virtual:0", "ch1 virtual:1" */ }

#[test]
fn info_reports_a_recovered_file() { /* tronquer le fichier enregistré de 10 octets → "Recovered: yes" */ }

#[test]
fn info_rejects_a_non_log_file() { /* fichier texte et fichier vide → échec, stderr contient "not a valid bglog file" */ }

#[test]
fn info_handles_an_empty_recording() { /* LogWriter::create + finish sans trame → "Frames: 0", "Duration: 0.000 s" */ }
```

- [ ] **Step 2: Run** `cargo test -p busgenius --test info` — Expected: FAIL.
- [ ] **Step 3: Implement** `info.rs`.
- [ ] **Step 4: Run** `cargo test -p busgenius` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(cli): info command`

---

### Task 11: Documentation — ADR du format et vérification finale

**Files:**
- Create: `docs/adr/0001-format-natif.md` (gabarit `docs/adr/0000-template.md`, en français)
- Modify: `docs/adr/README.md` (ligne ADR 0001), `crates/logio/Cargo.toml` (`description` : retirer « not implemented yet »), `crates/logio/src/lib.rs` (doc de crate), `README.md` (section Development : exemples `record` / `info`, test de charge 1 h)

- [ ] **Step 1: Write** l'ADR : contexte (ADR-006, F-LOG-01), décision = spec §5.4 recopiée et à jour du code réel, conséquences (récupération, marqueurs de trou, pas de compression, ordre d'arrivée et non chronologique entre canaux).
- [ ] **Step 2: Run** la vérification complète :
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cargo run -p busgenius --release -- record -o target/demo.bglog --duration 5` puis `cargo run -p busgenius --release -- info target/demo.bglog`
  - Expected : tout vert, `Lost: 0`, `Recovered: no`.
- [ ] **Step 3: Commit** `docs: native log format ADR and usage`

Test d'1 h manuel (hors CI) : `BUSGENIUS_LOAD_SECS=3600 cargo test -p busgenius-engine --release --test load`.

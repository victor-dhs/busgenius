# Validation M2 : application desktop (trace en direct)

Date : 2026-12-01, checklist mise à jour le 2026-12-07 après la refonte de l'interface (branche `feature/ui-design`). Périmètre : app Tauri minimale (connexion, trace défilante, vue fixe, filtres, état du bus).

L'app **n'émet aucune trame** (pas de générateur sur une interface `pcan:`) ; l'adaptateur acquitte néanmoins les trames sur le bus sauf si `Listen only` est coché.

## Limites connues

- Tampon de trace : 1 000 000 trames (~90 Mo) ; au-delà, les plus anciennes sont écrasées (« N frames overwritten » en pause).
- `Connect` est désactivé tant qu'une session est ouverte : faire `Disconnect` d'abord.
- TEC/REC et charge du bus non affichés.
- Un seul canal dans l'UI.
- Rail de vues masqué : il reviendra avec les vues suivantes (DBC, émission, courbes).
- Filtres enregistrés, disposition, colonnes et tri stockés dans le `localStorage` du WebView en attendant le fichier de session (voir [ADR-0002](../adr/0002-filtres-enregistres.md)).

## Résultats automatiques

Exécutés le 2026-12-01 sur `main` (état de travail non commité).

| Commande | Résultat |
|---|---|
| `cargo fmt --all --check` | OK |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK (un avertissement `unused_dependencies` du manifeste de `busgenius-dbc`, non bloquant) |
| `cargo test --workspace` | 229 réussis, 0 échec, 11 ignorés (tests matériels PCAN et test de perf) |
| `pnpm format:check` (dans `app/`) | OK |
| `pnpm lint` | OK |
| `pnpm typecheck` | OK |
| `pnpm test` (vitest) | 5 réussis (1 fichier) |
| `pnpm build` | OK (27 modules, JS 227 ko / 71 ko gzip) |

### Performance (build release, tampon plein de 1 M trames)

`cargo test --release -p busgenius-engine --test trace_store -- --ignored --nocapture`

| Opération | Mesure | Seuil |
|---|---|---|
| `trace_tail(100)` | 13,4 µs | < 2 ms |
| `trace_window(500000, 100)` | 6,9 µs | < 2 ms |
| `set_filter(100-1FF)` sur 1 M trames (reconstruction de l'index) | 12,4 ms | < 200 ms |

### Mesure avec l'interface refondue (2026-12-07)

`pnpm tauri dev --release`, bus `virtual` avec le générateur à 9 000 trames/s, défilement à la molette dans la trace et dans la vue fixe. Constat : fluidité meilleure qu'avant les deux correctifs de défilement (une seule requête de fenêtre en cours dans la trace en pause, un rendu par image dans la vue fixe) ; jugée suffisante, pas d'optimisation supplémentaire pour l'instant. Valeur exacte des fps non relevée.

En `pnpm tauri dev` sans `--release`, le moteur Rust est compilé en debug et l'interface peut perdre des images au défilement : ce mode n'est pas représentatif.

## Checklist manuelle (à faire par Victor)

Lancer l'app en **build optimisé** : `cd app` puis `pnpm tauri dev --release` (Rust optimisé ; sans `--release`, le moteur est en debug et les mesures de fluidité ne sont pas représentatives). Pour les points 1 à 3, interface `virtual` ; pour les points 4 à 6, `pcan:usb1` branché sur l'appareil à 250 kbit/s (aucune trame émise par l'app).

1. **Tenue en charge** : choisir `virtual`, « Generator rate (frames/s) » = 9000, `Connect`, laisser tourner 5 min.
   Attendu : `UI … fps` (barre du bas) ≥ 30 ; la barre du bas affiche `CONNECTED` et `0 lost`, la barre du haut ≈ 9000 `Frames/s`.
   Si l'UI fps est < 30 avec le générateur virtuel (2 048 IDs distincts → 2 048 lignes dans la vue fixe), le signaler : la vue fixe pourrait nécessiter un plafond de lignes.
   Résultat :

2. **Pause et reprise** : `Pause` pendant 1 min puis `Resume`. En pause, tester la molette et le curseur. Tester aussi la molette en direct : vers le haut, la trace passe en `PAUSED` ; vers le bas jusqu'en bas, elle repasse en `LIVE`.
   Attendu : `0 lost` après reprise ; navigation fluide ; si le tampon a tourné, `N frames overwritten` s'affiche à côté du curseur.
   Résultat :

3. **Filtres** : ajouter `100-1FF` dans la liste `IDs` (`Add`), choisir `Show only these`, puis passer l'interrupteur `Off` / `On` du panneau sur `On` ; repasser sur `Hide these` puis `Apply changes`. Essayer ensuite `Mask`, `Format`, `Direction`, les cases `Data` / `Remote` / `Error`. Saisir un ID invalide (ex. `ZZZ`).
   Attendu : la trace et la vue fixe suivent le filtre ; `Changes not applied` s'affiche tant qu'une modification n'est pas appliquée ; `Off` laisse tout passer sans effacer la liste ; un ID invalide est refusé avec un message et le filtre actif ne change pas.
   Résultat :

4. **Matériel PCAN-USB** : choisir `pcan:usb1`, `Bitrate` 250000, `Connect` (laisser `Listen only` décoché ; le cocher uniquement si un autre nœud acquitte déjà l'appareil, sinon l'adaptateur doit acquitter les trames).
   Attendu : la trace se remplit ; la vue fixe montre les IDs et périodes de l'appareil, cohérents avec `busgenius dump` sur un enregistrement du même bus ; aucune trame n'est émise par l'app.
   Résultat :

5. **Débranchement et reconnexion** : débrancher l'USB en cours de session, puis `Disconnect`, puis reconnecter.
   Attendu : après débranchement `ADAPTER DISCONNECTED (trace kept)` et trace navigable ; après `Disconnect` : `DISCONNECTED (trace kept)` ; après une nouvelle connexion, la trace est vidée.
   Résultat :

6. **Fermeture propre** : fermer l'app alors qu'elle est connectée à `pcan:usb1`, la relancer, se reconnecter à `pcan:usb1`.
   Attendu : aucune erreur de type « canal occupé » (l'interface PCAN a bien été fermée à la sortie).
   Résultat :

7. **Filtres enregistrés** : avec un filtre actif, `Save as new`, le nommer, redémarrer l'app, le choisir dans `Saved filter` ; revenir sur `None (no filter)`.
   Attendu : le filtre est rechargé et appliqué ; `None` vide le panneau et coupe le filtre.
   Résultat :

8. **Disposition et vue fixe** : glisser un panneau par son onglet à côté d'un autre puis dans un autre (en onglet), redimensionner, fermer un panneau puis le rouvrir depuis `+ Panel`, essayer `Reset layout` ; dans la vue fixe, trier par `ID` puis par `Age`, chercher un ID ou des octets, masquer une colonne avec `Columns`, activer `Highlight changes`. Redémarrer l'app.
   Attendu : la disposition et chaque réglage sont conservés au redémarrage ; tri et recherche suivent le trafic sans saut de lignes.
   Résultat :

# Validation de la lecture et du décodage DBC

Essais du 2026-12-27, sous Linux, sur `crates/dbc`. La décision qu'ils ont motivée est dans [ADR-0003](../adr/0003-lecteur-dbc.md).

## Fichiers

432 DBC publiques différentes, doublons retirés. Elles ne sont pas copiées dans le dépôt.

| Origine | Fichiers |
|---|---|
| BogGyver/opendbc | 141 |
| commaai/opendbc | 103 |
| cantools | 95 |
| dbcppp | 55 |
| canmatrix | 10 |
| dbcc | 7 |
| dbc-codegen | 4 |
| can-dbc, SavvyCAN, BUSMASTER, CANdevStudio, DbcParser | 3 chacun |
| dbc-parser (msalau), model3dbc | 1 chacun |

## Lecture

| Lecteur | Ouverts | Refusés |
|---|---|---|
| `crates/dbc` | 432 | 0 |
| `can-dbc` | 424 | 8 |
| cantools 46.0.0 | 400 | 32 |

« Ouvert » ne veut pas dire « sans défaut » : les instructions illisibles sont ignorées, avec un avertissement.

**Ce qui faisait refuser les 8 fichiers par `can-dbc`** : attributs sans guillemets, `VAL_` tronqué, type `ENU` ou `BOOL` au lieu de `ENUM` ou `INT`, signal `@2+`, identifiant de plus de 29 bits, en-tête `/* */`, étiquettes à valeur décimale.

**Comparaison avec cantools** sur les 400 fichiers qu'il ouvre, soit 58 691 signaux dont 35 359 Motorola et 2 658 multiplexés (position, ordre des octets, type, facteur, offset, unité, multiplexage) : 399 fichiers identiques. L'écart est dans `vw_pq.dbc`, où un multiplexage est marqué `m` sans numéro : nous gardons ces 4 signaux, sans valeur.

**Avertissements** sur les 432 fichiers :

| Raison | Nombre |
|---|---|
| Signal qui dépasse de son message | 66 |
| Identifiant de plus de 29 bits | 32 |
| Longueur de signal invalide | 23 |
| Multiplexage invalide | 5 |
| Instruction illisible | 5 |
| Flottant de longueur non gérée | 3 |
| Identifiant en double | 3 |

## Décodage

Pour chaque message, 30 trames (tout à 0, tout à 1, puis aléatoires avec le plus souvent une valeur de multiplexeur déclarée) sont décodées par `Message::decode` et par cantools.

| Mesure | Résultat |
|---|---|
| Trames comparées | 272 787 |
| Valeurs de signaux comparées | 1 684 500 |
| Textes `VAL_` comparés | 164 925 |
| Trames avec un écart | 68 |

Les 68 écarts viennent de trois messages :

- `floating_point_16.dbc` (30 trames) : cantools gère les flottants sur 16 bits, pas nous. Le signal est affiché sans valeur, avec un avertissement.
- `vw_pq.dbc` (30 trames) : le multiplexage sans numéro décrit plus haut.
- `example.dbc` de dbc-codegen (8 trames) : la même valeur a deux textes dans `VAL_`. Nous gardons le premier, cantools le dernier.

Non comparés : 1 023 trames que cantools refuse de décoder, 37 messages où deux signaux portent le même nom et 10 messages en double ou de longueur non CAN.

## Fichiers abîmés

Les fichiers sont coupés et modifiés au hasard, relus, puis des trames aléatoires sont décodées avec le résultat : 345 795 fichiers abîmés en 40 s, aucun plantage, 12 ms au plus pour un fichier.

Le test `crates/dbc/tests/tolerance.rs` refait un essai du même genre, plus petit, à chaque `cargo test`.

## Limites

- La plupart des fichiers n'indiquent pas l'outil qui les a écrits : nous ne pouvons pas affirmer que chaque outil est couvert.
- Les valeurs sont comparées à cantools, pas encore à CANalyzer comme le prévoit [PERIMETRE_MVP.md](../../PERIMETRE_MVP.md).
- Un texte dans un autre encodage qu'UTF-8 ou Windows-1252 (anciens fichiers asiatiques) s'affiche mal. Le décodage n'en dépend pas.
- Les programmes de comparaison ne sont pas dans le dépôt.

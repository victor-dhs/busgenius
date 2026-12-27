# ADR-0002 — Stockage provisoire des filtres enregistrés côté front

| Champ | Valeur |
|---|---|
| Statut | Accepté |
| Date | 2026-12-06 (complété le 2026-12-07 : autres préférences d'interface ; le 2026-12-27 : DBC ouvertes) |

## Contexte

Le panneau de filtres permet d'enregistrer un jeu de filtres sous un nom (« Saved filter ») pour le réappliquer plus tard. Ces jeux doivent survivre à un redémarrage de l'application.

Leur place naturelle est le fichier de session (F-SES-01), qui regroupera canaux, DBC, filtres, liste d'émission et layout des courbes. Ce fichier n'existe pas encore côté Rust. [ADR-001](../../PERIMETRE_MVP.md#3-décisions-darchitecture-structurantes) fait du backend la source de vérité pour les **données du bus** ; un filtre enregistré est une préférence d'interface, pas une donnée du bus.

## Décision

En attendant F-SES-01, les filtres enregistrés sont stockés **par le front**, dans le `localStorage` du WebView, sous une seule clé :

- **Clé** : `busgenius.filterProfiles`
- **Valeur** : JSON versionné

```json
{
  "version": 1,
  "profiles": [
    {
      "name": "Moteur",
      "draft": {
        "idMode": "only",
        "rules": [{ "key": "…", "from": 256, "to": 511, "enabled": true }],
        "mask": "",
        "format": "any",
        "direction": "any",
        "kinds": { "data": true, "remote": true, "error": true },
        "channels": ""
      }
    }
  ]
}
```

`draft` est l'état complet du panneau (`FilterDraft`, `app/src/features/filters/filter-draft.ts`), pas les arguments envoyés au backend : on recharge ainsi la liste d'IDs telle que l'utilisateur l'a saisie (avec les lignes désactivées et le mode Hide / Show only), et les plages complémentaires sont recalculées à l'application. Les IDs (`from`, `to`) sont stockés en nombres décimaux.

Le code est dans `app/src/features/filters/profile-storage.ts` (`loadProfiles`, `saveProfiles`, `upsertProfile`, `removeProfile`) :

- La lecture est défensive : une valeur illisible, une autre `version` ou une entrée mal formée sont ignorées, sans casser le panneau. Les champs absents d'un `draft` reprennent la valeur de `DEFAULT_DRAFT`, ce qui permet d'ajouter un champ au panneau sans changer de version.
- Toute modification de structure incompatible incrémente `version`.
- La liste est triée par nom ; enregistrer sous un nom existant remplace l'entrée.

### Autres préférences d'interface

Les autres réglages de l'interface suivent la même règle (stockage local en attendant F-SES-01, lecture défensive qui revient à la valeur par défaut) :

| Clé | Contenu | Code |
|---|---|---|
| `busgenius.workspace` | `{ "version": 1, "layout": … }` : disposition des panneaux (JSON produit par dockview : panneaux ouverts, groupes, onglets et tailles). Une disposition illisible, d'une autre version ou qui cite un panneau inconnu est remplacée par la disposition par défaut | `app/src/features/workspace/layout-storage.ts` |
| `busgenius.traceColumns`, `busgenius.fixedColumns` | `{ "hidden": ["kind"] }` : colonnes **masquées** (une colonne ajoutée plus tard apparaît donc d'elle-même) | `app/src/hooks/use-stored-columns.ts` |
| `busgenius.fixedSort` | `{ "column": "id", "descending": false }` ou `null` : tri de la vue fixe | `app/src/features/trace/fixed-sort.ts` (`parseSort`) |
| `busgenius.highlightChanges` | `true` / `false` : surlignage des octets qui changent dans la vue fixe | `app/src/hooks/use-stored-flag.ts` |
| `busgenius.databases` | `{ "version": 1, "paths": ["C:\\…\\moteur.dbc"] }` : chemins des DBC ouvertes, dans l'ordre, relues au démarrage | `app/src/features/databases/database-storage.ts` |

## Emplacement sur disque

Le `localStorage` est géré par le moteur du WebView, pas par l'application. Sous Windows (WebView2) :

```
%LOCALAPPDATA%\io.busgenius.app\EBWebView\Default\Local Storage\leveldb\
```

C'est une base LevelDB, non lisible directement. Pour consulter ou effacer les filtres : clic droit dans l'application → Inspecter → onglet Application → Local Storage.

Le stockage dépend de l'origine de la page : `pnpm tauri dev` sert l'interface depuis `http://localhost:5173`, l'application compilée depuis `http://tauri.localhost`. **Les filtres enregistrés en développement n'apparaissent donc pas dans l'application compilée**, et inversement.

## Conséquences

- Aucune commande Rust à ajouter : la fonctionnalité est livrable tout de suite et testée côté front (`profile-storage.test.ts`, `filters.test.tsx`).
- Les filtres sont liés à une machine et à un utilisateur Windows : pas de partage entre postes, pas de versionnement dans git, perdus si le profil WebView est effacé.
- À la création du fichier de session (F-SES-01), les filtres enregistrés et les préférences ci-dessus y migreront. Prévoir une reprise unique des clés `busgenius.*` vers la session, puis leur suppression.
- Si les filtres par entrée (voir PERIMETRE_MVP.md §5) sont implémentés, `FilterDraft` change de forme : incrémenter `version` ou convertir les anciennes entrées à la lecture.

## Alternatives écartées

- Fichier JSON géré par Rust (`tauri-plugin-store` ou commande dédiée) : partageable et lisible, mais demande une commande backend et un format qui serait refait avec F-SES-01. Reporté à F-SES-01.
- Ne rien enregistrer : la demande est de pouvoir réappliquer un jeu de filtres d'une ouverture à l'autre.

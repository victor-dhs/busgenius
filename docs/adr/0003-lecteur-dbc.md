# ADR-0003 — Lecteur DBC écrit dans le projet, sans la crate `can-dbc`

| Champ | Valeur |
|---|---|
| Statut | Accepté |
| Date | 2026-12-27 |

## Contexte

[PERIMETRE_MVP.md](../../PERIMETRE_MVP.md) prévoyait de lire les DBC avec la crate `can-dbc`. Une première version a été écrite avec elle, puis essayée sur 432 fichiers publics.

`can-dbc` vérifie tout le fichier avec une grammaire stricte : une seule instruction non prévue et le fichier entier est refusé. C'est arrivé pour 8 fichiers sur 432, souvent à cause d'une ligne sans effet sur le décodage, comme un attribut sans guillemets.

Or les DBC viennent d'outils différents, sont parfois corrigées à la main, et l'utilisateur ne peut pas toujours modifier celle qu'on lui donne. L'exigence retenue est : **une erreur dans une DBC ne doit pas empêcher de lire le reste, et ne doit jamais faire planter l'application.**

Les autres outils ne font pas tous le même choix :

- CANdb++ refuse le fichier en cas d'erreur de syntaxe ([exemple](https://github.com/commaai/opendbc/issues/329)) ;
- cantools aussi, en indiquant la ligne ([exemple](https://github.com/cantools/cantools/issues/734)) ;
- SavvyCAN charge ce qu'il peut et affiche « DBC file loaded with errors! » ([code](https://github.com/collin80/SavvyCAN/blob/master/dbc/dbchandler.cpp)).

## Décision

La lecture des DBC est écrite dans `crates/dbc`, sans dépendance à un lecteur externe. Elle se fait en trois temps :

1. **Texte** (`text.rs`) : UTF-8, sinon Windows-1252.
2. **Découpage** (`lexer.rs`) : une instruction commence par un mot-clé en début de ligne (`BO_`, `SG_`, `VAL_`…) et s'arrête au suivant. Une faute reste donc enfermée dans son instruction.
3. **Interprétation** (`syntax.rs`, `parse.rs`) : chaque instruction est lue seule. Si elle est illisible, elle est ignorée et un avertissement donne sa ligne et sa raison.

Deux règles complètent ce principe :

- **Ne jamais deviner une valeur.** Un signal dont la position, le facteur ou l'offset est illisible est ignoré. Un signal qui dépasse de son message reste visible, mais sans valeur.
- **Une seule erreur bloquante** : `DbcError::NotDbc`, quand le fichier ne contient rien qui ressemble à une DBC.

## Conséquences

- Les 432 fichiers s'ouvrent, contre 424 avec `can-dbc`. Les résultats sont dans [docs/bench/dbc.md](../bench/dbc.md).
- L'application devra montrer clairement les avertissements au chargement : une DBC ouverte en partie ne doit pas passer pour une DBC complète.
- Nous maintenons environ 1 300 lignes pour la lecture. En échange, un format inattendu se corrige chez nous, sans attendre une nouvelle version de la crate.
- Une façon d'écrire inconnue peut encore apparaître. Elle donnera un avertissement et une instruction ignorée. Ajouter alors le cas dans `crates/dbc/tests/tolerance.rs`.
- L'édition et l'écriture de DBC, hors MVP, partiront de ce modèle.

## Alternatives écartées

- **`can-dbc` seule** : moins de code, mais un fichier entier perdu pour une ligne fautive.
- **`can-dbc`, puis notre lecteur en cas d'échec** : deux lecteurs à maintenir, et un résultat qui dépend de celui qui a servi.
- **Corriger le texte avant de le donner à `can-dbc`** : il faut déjà découper et comprendre les instructions pour savoir quoi corriger, donc écrire l'essentiel d'un lecteur.

<div align="center">

# CleaNox

**Retrouvez les fichiers audio et vidéo qui encombrent vos dossiers.**

[![Version 2.0.2][badge-version]](CHANGELOG.md)
[![État de l’intégration continue sur main][badge-ci]][ci]
[![Versions Windows sur GitHub][badge-windows]][releases]
![Rust, édition 2024][badge-rust]

[Installation](#installation) · [Utilisation](#utilisation) · [Mises à jour](#mises-à-jour) · [Changelog](CHANGELOG.md)

<img src="docs/cleanox-analyse.png" alt="CleaNox affiche les noms, sous-dossiers et tailles des fichiers, avec une pastille sur les fichiers à supprimer." width="960">

<sub>Analyse de fichiers fictifs dans le dossier Archives, en thème sombre.</sub>

</div>

---

- 🔎 **Repérez** les fichiers qui correspondent à vos motifs. Par défaut, CleaNox recherche les fichiers `audio.ndf` et `*.wmv`.
- 📊 **Estimez** l’espace récupérable selon l’ancienneté des fichiers, avant de lancer une suppression.
- ♻️ **Confirmez** la liste des fichiers à mettre à la corbeille et consultez le bilan de l’opération.

## Installation

Sous Windows x64, téléchargez **`CleaNox.exe`** depuis les [publications GitHub][releases]. Placez-le dans un dossier où vous pouvez écrire, puis lancez-le.

## Utilisation

1. Choisissez un dossier avec **Parcourir…**, ou saisissez son chemin.
2. Cliquez sur **Analyser le dossier**. Chaque résultat affiche le nom du fichier, son sous-dossier relatif et sa date de modification en heure locale. Survolez la ligne pour voir le chemin complet.
3. Choisissez un critère. Une pastille avec un point d’exclamation signale les fichiers concernés. Cliquez sur **Supprimer**, puis vérifiez le dossier, le nombre de fichiers, la taille et le critère dans la confirmation.

| Critère dans CleaNox | Fichiers concernés |
| --- | --- |
| Plus de 6 mois | Modifiés il y a au moins 180 jours |
| **Plus de 3 mois** · par défaut | Modifiés il y a au moins 90 jours |
| Plus d’un mois | Modifiés il y a au moins 30 jours |
| Tous les fichiers | Tous les fichiers qui correspondent aux motifs |

Personnalisez les motifs dans **Options des fichiers**. Relancez l’analyse si vous changez de dossier ou de motifs. CleaNox résout le chemin du dossier choisi et affiche le dossier réel dans la confirmation. Le parcours ignore les liens symboliques et les jonctions à l’intérieur de ce dossier. Les fichiers dédupliqués et les fichiers OneDrive en ligne uniquement restent détectables. L’analyse se limite aux métadonnées des fichiers. Le bouton **Annuler** permet d’arrêter une opération et de voir ce qui a déjà été fait. Le bilan signale les fichiers disparus, modifiés ou devenus non éligibles.

> [!IMPORTANT]
> CleaNox fige la liste confirmée et vérifie chaque fichier avant d’agir. L’espace est libéré après vidage de la corbeille. Sous Windows, une confirmation distincte est proposée si le système signale une corbeille indisponible ou un fichier trop volumineux. Elle indique la cause pour chaque fichier.

Le dossier, le critère, les motifs et le thème sont mémorisés dans le dossier utilisateur de configuration `CleaNox`, généralement `%APPDATA%\CleaNox` sous Windows.

## Mises à jour

Sous Windows, ouvrez **À propos de** pour installer une version disponible. À partir de la version 2.0.0, CleaNox vérifie `CleaNox.exe.sha256` avant d’installer l’exécutable. Pendant la publication, la mise à jour reste indisponible tant que l’exécutable et son empreinte ne sont pas tous deux en ligne. Une empreinte incorrecte bloque l’installation. Si le dossier est protégé en écriture, déplacez l’exécutable vers un dossier accessible. Si le remplacement échoue, CleaNox tente de restaurer et de relancer la version précédente.

Depuis une version 1.2.x, la première mise à jour suit le mécanisme de cette ancienne version et retrouve l’exécutable grâce au nom `CleaNox.exe`.

[Publications GitHub][releases] · [Changelog](CHANGELOG.md)

[releases]: https://github.com/Gegarf/CleaNox/releases
[ci]: https://github.com/Gegarf/CleaNox/actions/workflows/ci.yml?query=branch%3Amain
[badge-version]: https://img.shields.io/badge/version-2.0.2-70afd8?style=flat&labelColor=1b2d3b
[badge-ci]: https://img.shields.io/github/actions/workflow/status/Gegarf/CleaNox/ci.yml?branch=main&style=flat&label=CI&labelColor=1b2d3b
[badge-windows]: https://img.shields.io/badge/Windows-x64-70afd8?style=flat&labelColor=1b2d3b
[badge-rust]: https://img.shields.io/badge/Rust-%C3%A9dition%202024-e4c386?style=flat&logo=rust&logoColor=white&labelColor=1b2d3b

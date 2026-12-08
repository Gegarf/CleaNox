# CleaNox

Application de bureau Rust avec interface graphique pour rechercher les fichiers
`audio.ndf` et `video_*.wmv` dans une arborescence.

## Utilisation

1. Choisissez un dossier avec **Parcourir…** ou saisissez son chemin.
2. Cliquez sur **Analyser le dossier** pour afficher les résultats.
3. Choisissez le critère de suppression : les fichiers modifiés il y a au moins
   90 jours (sélectionné par défaut), ceux modifiés il y a au moins 60 jours ou
   tous les fichiers.
4. Cliquez sur **Supprimer** et confirmez dans la fenêtre de dialogue.

L'analyse et la suppression sont exécutées en arrière-plan pour garder
l'interface réactive. Les liens symboliques de dossiers ne sont pas suivis.

## Compilation sous Windows

Installez Rust stable avec la cible MSVC et les outils de compilation Visual
Studio, puis lancez dans PowerShell depuis ce dossier :

```powershell
cargo build --release
```

L'application est générée dans `target\release\CleaNox.exe`.

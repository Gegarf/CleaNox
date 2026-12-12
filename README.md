# CleaNox

Application de bureau Rust avec interface graphique pour rechercher et supprimer des fichiers
`audio.ndf` et `*.wmv` dans une arborescence de fichiers.

## Utilisation

1. Choisissez un dossier avec **Parcourir…** ou saisissez son chemin.
2. Cliquez sur **Analyser le dossier** pour afficher les résultats.
3. Choisissez le critère de suppression : les fichiers modifiés il y a au moins
   90 jours (sélectionné par défaut), ceux modifiés il y a au moins 60 jours ou
   tous les fichiers.
4. Cliquez sur **Supprimer** et confirmez dans la fenêtre de dialogue.

L'analyse et la suppression sont exécutées en arrière-plan pour garder
l'interface réactive. Les liens symboliques de dossiers ne sont pas suivis.

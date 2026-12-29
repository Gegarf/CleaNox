# CleaNox

CleaNox est une application de bureau pour rechercher et supprimer des fichiers dans une
arborescence. Elle est destinée principalement à Windows. Les motifs par défaut sont
`audio.ndf` et `*.wmv`. Vous pouvez les modifier dans **Options des fichiers**.

## Analyser un dossier

1. Choisissez un dossier avec **Parcourir…** ou saisissez son chemin.
2. Cliquez sur **Analyser le dossier**. Les dates de modification s’affichent en heure locale.
3. Choisissez le critère de suppression selon la date de modification.

   | Critère affiché | Fichiers concernés |
   | --- | --- |
   | Plus de 6 mois | Modifiés il y a au moins 180 jours |
   | Plus de 3 mois | Modifiés il y a au moins 90 jours, critère par défaut |
   | Plus d’un mois | Modifiés il y a au moins 30 jours |
   | Tous les fichiers | Tous les fichiers qui correspondent aux motifs |

Si vous changez de dossier ou de motifs, relancez l’analyse pour obtenir de nouveaux résultats.
Les liens symboliques et les points de réanalyse Windows sont ignorés pendant le parcours.
Vous pouvez annuler l’analyse en cours et utiliser les résultats déjà recueillis.

## Mettre des fichiers à la corbeille

Cliquez sur **Supprimer**. La confirmation indique le dossier analysé, le nombre de fichiers,
leur taille totale et le critère retenu. CleaNox fige cette liste et vérifie à nouveau chaque
fichier avant d’agir. Le bilan signale les fichiers disparus, modifiés ou devenus non éligibles.

CleaNox utilise la corbeille par défaut. Quand elle refuse un fichier, comme sur certains partages
réseau ou supports amovibles, une deuxième confirmation permet de supprimer définitivement les
fichiers concernés. Vous pouvez annuler une suppression en cours et consulter le bilan des
fichiers déjà traités.

L’espace indiqué comme récupérable est libéré après vidage de la corbeille.

## Mettre CleaNox à jour

Sous Windows, ouvrez **À propos de** pour installer une version proposée par CleaNox. Les publications
GitHub fournissent `CleaNox.exe` et `CleaNox.exe.sha256`. À partir de la version 1.3.0, l’application
vérifie l’empreinte du téléchargement avant l’installation. Une empreinte absente ou incorrecte
bloque l’installation. Si CleaNox ne peut pas écrire dans son dossier, placez l’exécutable dans un
dossier où vous avez le droit d’écrire, puis relancez-le. Le programme d’installation conserve une
copie de secours et tente de restaurer et de relancer l’ancienne version si le remplacement échoue.

Les versions 1.2.x retrouvent le nouvel exécutable grâce au nom `CleaNox.exe`. Le téléchargement
initial depuis une 1.2.x suit le mécanisme de mise à jour de cette ancienne version.

Le dossier, le critère, les motifs et le thème sont mémorisés dans le dossier utilisateur de
configuration `CleaNox` (sous Windows, habituellement `%APPDATA%\CleaNox`).

# Journal des modifications

## 2.1.0

- Restructuration du code en modules : l'interface est divisée en composants (`page`, `table`,
  `dialogs`, `icons`, `theme`), la logique métier est groupée dans `logic/`, les utilitaires de
  formatage dans `format.rs` et la mise à jour divisée en vérification et installation.
- Renommage de `AudioNdbApp` en `CleaNoxApp`.

## 2.0.2

- Résultats plus compacts, avec le dossier affiché sous le nom du fichier et sans en-tête redondant.
- Fenêtres Options et À propos harmonisées avec la disposition de HoroDahDah, sans changement de couleurs.

## 2.0.1

- Résultats virtualisés à hauteur fixe, avec noms de fichiers, sous-dossiers relatifs,
  chemins complets en infobulle et colonnes de date et de taille alignées.
- Pastille avec point d’exclamation et infobulle sur les fichiers concernés par le critère
  de suppression. Les dates conservent le même contraste sur toutes les lignes.
- Champs, menus et libellés harmonisés dans les thèmes clair et sombre.
- Fenêtre minimale de 800 × 600 et défilement de la page lorsque la place manque.
  La carte d’espace affiche la taille récupérable.
- États distincts avant la première analyse, pendant l’analyse, après une annulation
  et quand aucun fichier ne correspond.

## 2.0.0

- Détection des fichiers dédupliqués et OneDrive à partir de leurs métadonnées. Les liens
  symboliques et les jonctions à l’intérieur de l’arborescence sont ignorés pendant le parcours.
- Le dossier choisi est résolu même si son chemin passe par un lien ou une jonction. La
  confirmation affiche le dossier réel, auquel s’appliquent les avertissements. La revalidation
  avant suppression vérifie les composants du chemin résolu.
- Affichage des chemins Windows sans préfixe technique, y compris pour les partages réseau.

- Suppression liée au dossier et aux motifs analysés. La liste confirmée est figée et chaque
  fichier est revalidé avant la suppression.
- Mise à la corbeille par défaut, confirmation distincte en cas de suppression définitive et
  avertissements pour les dossiers sensibles ou les motifs très larges. La suppression définitive
  est proposée uniquement pour les refus explicites de la corbeille Windows, avec le motif par fichier.
  L’avertissement couvre aussi les dossiers qui contiennent le dossier utilisateur.
- Progression et annulation de l’analyse et de la suppression, avec un bilan des opérations
  effectuées et des fichiers ignorés ou en échec.
- Liste virtualisée, tailles jusqu’aux To, dates en heure locale et affichage de l’espace
  récupérable après vidage de la corbeille.
- Mémorisation du thème clair ou sombre et migration de l’ancien critère de 60 jours vers 90 jours.
- Vérification SHA-256 des mises à jour Windows, sauvegarde de l’exécutable et restauration en
  cas d’échec de l’installation. Une publication incomplète affiche « Mise à jour pas encore
  disponible ».
- Découpage du code en modules, tests automatisés et vérifications Windows dans GitHub Actions.

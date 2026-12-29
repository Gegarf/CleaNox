# Journal des modifications

## 2.0.0

- Détection des fichiers dédupliqués et OneDrive à partir de leurs métadonnées. Les liens
  symboliques et les jonctions sont écartés à l’analyse et avant la suppression.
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

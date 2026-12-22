# MRS Music — ABANDONNÉ

<badge>Projet abandonné</badge>

**Statut : abandonné faute d'outils et de solutions techniques adaptées.**

Le développement de MRS Music est suspendu. Aucune nouvelle fonctionnalité, correction, compilation ou publication n'est prévue pour le moment.

Le dépôt et le code existant sont conservés à titre d'archive. Cette décision ne signifie pas que toutes les fonctionnalités décrites ci-dessous sont terminées ou garanties fonctionnelles.

## Dernier périmètre connu

MRS Music était conçu comme un lecteur musical natif Windows en Rust, avec notamment :

- Bibliothèque locale persistante et import de fichiers ou dossiers.
- Recherche, favoris, playlists et file de lecture.
- Lecture, pause, précédent, suivant, lecture aléatoire et répétition.
- Extraction des métadonnées et pochettes intégrées.
- Commandes multimédias Windows.
- Interface native légère, sans Electron.

## Intégration Spotify

L'intégration Spotify/Soloist était expérimentale et incomplète. Elle ne constituait pas une solution autonome répondant aux objectifs du projet :

- Aucun navigateur de catalogue Spotify complet dans l'application.
- Aucune synchronisation complète de la bibliothèque et des comptes.
- Dépendance à un moteur externe et à ses conditions d'accès.
- Pas de solution validée répondant au besoin d'une expérience entièrement gratuite, sans Premium ni Spotify Desktop.

Aucune promesse de compatibilité ou de fonctionnement n'est faite pour cette intégration.

## Archive technique

Le code source est conservé sur la branche `main-app`. Les instructions de compilation ci-dessous décrivent uniquement le point de départ technique et ne constituent pas une garantie de build actuel.

Pour consulter ou reprendre le projet, partir du code archivé et vérifier l'état des dépendances et des workflows avant toute utilisation.

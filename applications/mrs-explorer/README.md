# MRS Explorer

Explorateur de fichiers Windows indépendant, conçu autour d'un arbre hiérarchique multi-déploiement et d'une interface entièrement personnalisable.

## Objectifs du premier prototype
- Arbre de dossiers à développement indépendant, avec chargement à la demande.
- Navigation dans les lecteurs et dossiers Windows.
- Filtrage de l'arbre sans perdre le chemin des dossiers correspondants.
- Panneau de contenu synchronisé avec le dossier sélectionné.
- Base saine pour les panneaux déplaçables, les onglets et les presets.

## Stack
- Rust + Tauri 2 pour le moteur système et la fenêtre native.
- Svelte 5 + TypeScript + Vite pour l'interface.
- Presets JSON (à venir), SQLite (à venir).

## Développement
Prérequis : Rust stable, Node.js LTS et les dépendances Windows de Tauri 2.

```powershell
cd applications/mrs-explorer
npm install
npm run tauri dev
```

## État
Prototype initial : navigation et exploration en lecture seule. Les opérations de modification de fichiers, le glisser-déposer et l'éditeur de disposition seront ajoutés après validation du socle.

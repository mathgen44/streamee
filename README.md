# Streamee

Interface légère pour streamers. Première fonction : **un pad de sons qui partent directement dans ton micro**,
avec ta voix, dans n'importe quel jeu (chat de proximité), Discord ou OBS, **sans micro virtuel**.

![Le pad de sons de Streamee](docs/screenshots/main.png)

## Captures

| Mode édition : glisser un pad sur une autre case | Fiche d'un pad : couleur, icône ou image, volume, raccourci |
|---|---|
| ![Mode édition](docs/screenshots/edit.png) | ![Fiche d'un pad](docs/screenshots/pad.png) |

| Réglages : choix du micro, retour casque, taille de la grille |
|---|
| ![Réglages](docs/screenshots/settings.png) |

## Comment ça marche

Les solutions habituelles (Virtual Audio Cable, VoiceMeeter) ajoutent un faux micro qu'il faut choisir partout,
et elles entrent souvent en conflit avec d'autres logiciels audio (SteelSeries GG…).

Streamee fait autrement : il pose un petit **filtre audio Windows (APO)** sur ton vrai micro.
Les jeux et logiciels continuent d'utiliser ton micro habituel ; le filtre y ajoute simplement les sons du pad.

```
Streamee (pad)  ──►  tampon partagé  ──►  filtre APO sur le micro  ──►  jeu / Discord / OBS
       │            (ProgramData)          (voix + sons)
       └──►  retour casque (tu t'entends aussi)
```

- `apo/` — le filtre (DLL C++, chargé par `audiodg.exe`). S'il ne trouve pas Streamee, il laisse passer le micro tel quel.
- `scripts/` — installation et désinstallation du filtre sur un micro, avec sauvegarde des réglages d'origine.
- `src-tauri/` — l'application (Rust) : décodage des sons, mixage, envoi au filtre, retour casque, raccourcis globaux.
- `ui/` — l'interface du pad (HTML/CSS/JS, sans framework).

## Utilisation

0. Télécharge l'installateur depuis la page [Releases](https://github.com/mathgen44/streamee/releases).
1. Lance Streamee, glisse des sons dans la fenêtre (MP3, WAV, FLAC, OGG, M4A…).
2. **⚙ Réglages → Envoi dans le micro** : choisis ton micro puis **Installer sur ce micro**.
   Windows demande l'autorisation administrateur, et le service audio redémarre (deux secondes de coupure).
3. La pastille en haut passe au vert (« en direct ») dès qu'un logiciel utilise le micro : les sons y partent.

- Clic sur un pad : lecture. Clic droit (ou mode **✎ Édition**) : nom, couleur, icône ou image, volume, boucle, comportement au second appui, raccourci.
- La grille fait *colonnes × lignes* (⚙ Réglages, ou **− / +** en mode Édition). Clic sur une case vide, ou fichier glissé dessus : le son s'y place.
- En mode Édition, glisse un pad sur une autre case pour le déplacer (s'il y en a déjà un, ils échangent leur place).
- Glisse une image (PNG, JPG, GIF, WebP, SVG…) sur un pad pour l'illustrer.
- **Raccourcis globaux** : ils marchent même quand le jeu a le focus (`Ctrl+Alt+Retour` coupe tout par défaut).
- Deux volumes : 🎙 ce que les autres entendent, 🎧 ce que tu entends.
- **Retirer de tous les micros** remet exactement les réglages d'origine.

## Limites connues

- Windows 10/11 uniquement.
- Si le micro avait déjà un effet propre au fabricant (hors chaîne « composite »), il est mis de côté pendant que Streamee est installé, et remis à la désinstallation.
- Le filtre est posé comme **effet du micro lui-même** (EFX) : il s'applique aussi aux logiciels qui ouvrent le micro en mode « brut », comme Discord. Seul le **mode exclusif** (rare) le contourne.
- Si tu utilises **SteelSeries Sonar** (ou un autre logiciel qui crée un micro virtuel), installe Streamee sur le micro virtuel (« SteelSeries Sonar - Microphone ») et non sur le vrai micro : sinon la réduction de bruit de Sonar efface les sons.
- Les suppressions de bruit des logiciels eux-mêmes (Krisp dans Discord, par exemple) peuvent atténuer les sons, puisqu'elles ne gardent que la voix.
- Pour déclencher un pad depuis un Stream Deck ou un script : `streamee.exe --play "nom du pad"` (et `--stop` pour tout couper).
- Le filtre doit être réinstallé si Windows recrée le périphérique (nouveau pilote, autre port USB).

## Compiler

Prérequis : Visual Studio 2022 (C++), CMake, Rust stable.

```powershell
cmake -S apo -B apo/build -A x64
cmake --build apo/build --config Release
cd src-tauri
cargo test
npx @tauri-apps/cli@2 dev     # ou : build, pour l'installateur
```

Le workflow GitHub Actions construit l'installateur à chaque push et le publie en brouillon sur les tags `v*`.

## Licence

MIT — mathgen44

# Installer et essayer Anyvox

Anyvox traduit la voix en direct sur Windows : une vidéo, un stream ou un appel. C'est une
**version d'essai** : des défauts sont à prévoir.

Il te faut **Windows 11**, un **casque ou des écouteurs**, et un **compte Google** (18 ans ou plus)
pour créer ta clé Gemini.

## 1. Télécharger

Ouvre la [page des versions](https://github.com/Hotman75/anyvox/releases). Sous **Assets** de la
première version, télécharge le fichier `Anyvox_…_x64-setup.exe`.

## 2. Installer

1. Lance le fichier téléchargé.
2. Windows peut afficher « Windows a protégé votre ordinateur », car Anyvox n'a pas de certificat
   payant. Si le fichier vient bien de la page ci-dessus, clique sur **Informations
   complémentaires**, puis sur **Exécuter quand même**. Sinon, ne le lance pas.
3. À la fin, Anyvox propose d'installer **VB-CABLE**, qui porte ta voix traduite dans tes appels.
   Accepte la demande de Windows, puis le redémarrage proposé. Tu peux refuser si tu veux seulement
   écouter une traduction : Anyvox te le reproposera.

## 3. Créer ta clé Gemini

Au premier lancement, Anyvox demande tes langues, puis ta clé : suis le
[guide de la clé](gemini-key.fr.md). Chacun crée la sienne ; ne la partage jamais.

## 4. Essayer

- **Une vidéo** (le plus simple, sans câble) : lance une vidéo en langue étrangère, choisis l'onglet
  **Écouter**, les deux langues, puis **Démarrer** et l'application qui joue la vidéo.
- **Un appel, pour comprendre l'autre** : rejoins l'appel, choisis **Appel** et **L'autre**, puis
  **Démarrer** et ton application d'appel.
- **Un appel, pour être compris aussi** : choisis **Les deux**. Dans les réglages audio de ton
  application d'appel, prends **CABLE Output** comme micro. Après l'appel, remets ton vrai micro.

La traduction arrive quelques secondes après la parole : c'est normal.

**Préviens les personnes de l'appel** : leur voix est envoyée à Google pour être traduite, et il
faut leur accord.

## Problèmes connus

- Au tout début d'une session, un mot peut être coupé ou haché.
- Quand plusieurs personnes parlent en même temps, la traduction a du mal : des phrases peuvent se
  mélanger ou manquer.
- Quand elles parlent à tour de rôle, la voix traduite garde parfois un moment le timbre de la
  personne d'avant (une voix de femme pour un homme, par exemple). Arrêter puis redémarrer ouvre une
  nouvelle session.
- Redémarrer juste après un arrêt peut prendre environ 2 secondes.
- En écoutant un navigateur, le son de tous ses onglets baisse pendant la traduction.

## Un problème ?

Note ce que tu faisais, les langues, l'application et l'heure, puis dis-le à la personne qui t'a
envoyé Anyvox, ou ouvre un [ticket](https://github.com/Hotman75/anyvox/issues) (il est public). Le
journal `%LOCALAPPDATA%\Anyvox\logs\anyvox.log` peut aider ; il ne contient ni son, ni texte
traduit, ni clé.

Pour désinstaller : **Paramètres > Applications > Applications installées** dans Windows.

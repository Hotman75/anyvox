# Installer et essayer Anyvox

*[In English](install.md)*

Anyvox traduit la voix en direct sur Windows : une vidéo, un stream ou un appel. C'est un
**projet jeune** : des défauts sont à prévoir.

Il te faut **Windows 11** (64 bits), un **casque ou des écouteurs**, et un **compte Google** (18 ans
ou plus) pour créer ta clé Gemini.

## 1. Télécharger

[Télécharge Anyvox](https://anyvox.app/download). Le même fichier est sur GitHub, dans la
[page des versions](https://github.com/Hotman75/anyvox/releases), sous **Assets**.

La politique de signature est sur la page [politique de signature du code](code-signing.fr.md).

Facultatif, mais conseillé : contrôle le fichier. Dans PowerShell, dans le dossier du téléchargement,
lance `Get-FileHash Anyvox_*_x64-setup.exe`. Le résultat doit être le même que dans le fichier
`SHA256SUMS.txt` de la même version sur GitHub (majuscules ou minuscules, peu importe).

## 2. Installer

1. Lance le fichier téléchargé. Anyvox s'installe pour ton compte Windows seulement, sans droits
   d'administrateur.
2. Windows peut afficher « Windows a protégé votre ordinateur », car Anyvox n'a pas de certificat
   payant. Si le fichier vient bien d'un des deux liens ci-dessus et, si tu l'as contrôlé, que le
   SHA-256 correspond, clique sur **Informations complémentaires**, puis sur **Exécuter quand
   même**. Sinon, ne le lance pas.

   ![L'alerte « Windows a protégé votre ordinateur », avec le lien Informations complémentaires](images/smartscreen-1.fr.png)
   ![La même alerte après le clic : le nom du fichier, Anyvox_0.2.1_x64-setup.exe, et le bouton Exécuter quand même](images/smartscreen-2.fr.png)

3. À la fin, Anyvox propose d'installer **VB-CABLE**, qui porte ta voix traduite dans tes appels.
   Accepte la demande de Windows, puis le redémarrage proposé. Tu peux refuser si tu veux seulement
   écouter une traduction.

Si tu as refusé VB-CABLE, le bouton **Installer VB-CABLE** dans Réglages > Audio fait la même chose.
En cas d'échec, télécharge-le sur [vb-audio.com/Cable](https://vb-audio.com/Cable/), extrais toute
l'archive, lance le programme d'installation en tant qu'administrateur, puis redémarre ton ordinateur.

VB-CABLE est un donationware de [VB-Audio](https://vb-audio.com) (www.vb-cable.com). C'est un produit
à part, que la licence d'Anyvox ne couvre pas : l'installateur contient le paquet de VB-Audio, sans
modification. S'il t'est utile, pense à soutenir son auteur.

## 3. Créer ta clé Gemini

Au premier lancement, Anyvox demande tes langues, puis ta clé : suis le
[guide de la clé](gemini-key.fr.md). Chacun crée la sienne ; ne la partage jamais. Anyvox te fait
ensuite entendre ta voix traduite, avant ton premier appel.

## 4. Essayer

- **Une vidéo** (le plus simple, sans câble) : lance une vidéo en langue étrangère, choisis l'onglet
  **Écouter**, les deux langues, puis **Démarrer** et l'application qui joue la vidéo.
- **Un appel, pour comprendre l'autre** : rejoins l'appel, choisis **Appel** et **L'autre**, puis
  **Démarrer** et ton application d'appel.
- **Un appel, pour être compris aussi** : choisis **Les deux**. Dans les réglages audio de ton
  application d'appel, prends **CABLE Output** comme micro, et garde ton vrai micro comme micro par
  défaut de Windows.

Le câble ne transporte du son que pendant qu'Anyvox traduit ta voix : remets ton vrai micro pour les
appels sans Anyvox, ou quand seul l'autre est traduit. Étapes pour chaque
application : [Quel micro choisir](choose-microphone.fr.md).

La traduction arrive quelques secondes après la parole : c'est normal.

**Préviens les personnes de l'appel** : leur voix est envoyée à Google pour être traduite, et il
faut leur accord.

Anyvox te prévient quand une nouvelle version est disponible, et ne l'installe que si tu le demandes.

## Un problème ?

Vois l'[aide et les problèmes connus](help.fr.md).

## Désinstaller Anyvox

Dans Windows, ouvre **Paramètres > Applications > Applications installées**. Tes réglages et ta clé
sont gardés, sauf si tu coches la case qui supprime les données de l'application. VB-CABLE reste en
place : il se désinstalle à part.

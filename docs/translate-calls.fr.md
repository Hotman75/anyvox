# Traduire un appel en temps réel : Discord, Teams, Zoom, Meet

*[In English](translate-calls.md)*

Tu parles français, la nouvelle compagne de ton ami ne parle qu'espagnol, et vous êtes en appel
Discord ce soir. Avec Anyvox, tu parles français et elle entend de l'espagnol ; elle répond en
espagnol et tu entends du français dans ton casque. Anyvox est un traducteur vocal temps réel pour
Discord et tes autres applications d'appel, dans les deux sens, sur ton propre ordinateur. **Aucun
bot à inviter**, et l'autre n'installe rien.

Anyvox marche avec les applications d'appel que tu utilises déjà : Discord d'abord, et aussi
Teams, Zoom, et Meet dans ton navigateur. C'est un projet jeune : des défauts sont
à prévoir.

## Ce qu'il te faut

- **Windows 11**, 64 bits.
- **Un casque ou des écouteurs**, fortement conseillés : ils gardent la traduction hors de ton micro.
- **Une clé Gemini** de Google, gratuite pour commencer : vois [Ta clé Gemini](gemini-key.fr.md).
- **VB-CABLE**, un câble audio virtuel, pour que l'autre entende ta voix traduite. L'installateur
  d'Anyvox propose de l'installer. Inutile si tu veux seulement comprendre l'autre.
- Une application d'appel qui laisse **choisir son micro** : Discord, Teams, Zoom et le navigateur le
  permettent.

## Étapes

1. [Installe Anyvox](install.fr.md), accepte VB-CABLE à la fin, puis redémarre ton ordinateur.
2. Rejoins ton appel comme d'habitude.
3. Dans les **réglages audio de ton application d'appel**, prends **CABLE Output** comme micro. Garde
   ton vrai micro comme micro par défaut de Windows.
   Étapes pour chaque application : [Quel micro choisir](choose-microphone.fr.md).
4. Dans Anyvox, choisis le mode **Appel**, puis **Ma langue** et **Autre langue**.
5. Sous **Qui est traduit ?**, choisis **Les deux** : ta voix pour l'autre, et la sienne pour toi.
6. Appuie sur le bouton rond (**Démarrer la traduction**), choisis ton application d'appel dans la liste (**Quelle application
   traduire ?**), puis appuie encore sur **Démarrer**. Les applications apparaissent quand elles
   jouent du son : rejoins d'abord l'appel.
7. Parle. La traduction arrive en quelques secondes.

Pour arrêter ou relancer sans revenir à la fenêtre, utilise la bulle flottante (**Mode flottant**),
l'icône de la zone de notification ou le raccourci `Ctrl+Alt+T`. `Ctrl+Alt+P` met en pause et reprend.

Pour Meet, ou Discord dans un navigateur, l'application à choisir est ton navigateur. Anyvox entend
tout le navigateur : garde un seul onglet qui joue du son, celui de l'appel.

Si tu veux seulement comprendre l'autre, choisis **L'autre** au lieu de **Les deux** : pas de câble,
et ton vrai micro reste le micro de l'appel.

## Lire la traduction, ou taper un mot

- **La lire :** **Afficher le texte**, en haut de la fenêtre, ouvre un volet avec les phrases
  traduites, celles de l'autre et les tiennes. Le bouton haut-parleur du volet coupe et remet la voix
  traduite. **Sous-titres en flottant** les affiche dans un bandeau à placer où tu veux sur l'écran ;
  un bouton de la bulle flottante fait pareil.
- **Taper un mot :** quand un mot te manque, écris-le sous **Traduire un mot ou une phrase**, dans le
  volet, et lis-le dans l'autre langue. `Ctrl+Alt+K` ouvre le même champ dans une petite fenêtre
  flottante, et `Échap` la ferme. Ce que tu tapes part chez Google pendant que tu écris.

## Limites

- **Délai :** la traduction arrive quelques secondes après la parole. Laisse une courte pause avant
  de répondre.
- **Un à la fois :** quand plusieurs personnes parlent en même temps, la traduction a du mal et des
  phrases peuvent manquer.
- **Voix :** par défaut, l'autre entend ton propre timbre, et toi le sien. Quand les personnes
  parlent à tour de rôle, la traduction garde parfois un moment le timbre de la précédente. Chaque
  voix se change dans Réglages > Voix.
- **Sans casque,** la traduction que tu entends peut repartir dans ton micro. Active **Appel sans
  casque : couper le micro pendant la traduction** dans Réglages > Audio.
- **Préviens les personnes de l'appel.** Leur voix est envoyée à Google pour être traduite, et il
  faut leur accord. Vois [Confidentialité](privacy.fr.md).

## Questions fréquentes

### Comment traduire un appel Discord sans bot ?

Avec Anyvox, il n'y a rien à inviter. Il tourne sur ton ordinateur et entend le son de l'application
Discord. Rien n'est ajouté au serveur, et rien ne passe par un serveur d'Anyvox : le son va de ton
ordinateur à Google.

### L'autre doit-il avoir Anyvox ?

Non. Avec **Les deux**, ton ordinateur fait les deux sens : l'autre entend ta voix traduite par ton
micro, et tu entends la sienne dans ton casque. Tu peux parler avec quelqu'un qui ne parle pas ta
langue sans qu'il change quoi que ce soit.

### Pourquoi l'autre n'entend rien ?

Pendant qu'Anyvox traduit ta voix, le micro de ton application d'appel doit être **CABLE Output**.
Quand Anyvox est arrêté, ou quand seul l'autre est traduit, remets ton vrai micro. Plus de détails
dans [Aide et problèmes connus](help.fr.md).

### Combien ça coûte ?

Anyvox est gratuit, et tu peux commencer avec une clé Gemini gratuite : son débit est limité. Avec
une clé payante, Google facture environ 2,21 $ par heure de parole continue et par sens, à ses prix
du 15 décembre 2026. En appel, les silences entre les phrases ne sont presque pas envoyés. Détails
dans [Ta clé Gemini](gemini-key.fr.md).

### Ça marche sur téléphone ou sur Mac ?

Non. Anyvox ne tourne que sous Windows 11 : les appels sur ton téléphone ne sont pas traduits.

## Voir aussi

- [Installer Anyvox](install.fr.md)
- [Ta clé Gemini](gemini-key.fr.md)
- [Aide et problèmes connus](help.fr.md)
- [Traduire une vidéo ou un live](translate-videos.fr.md)
- [Traduire le chat vocal de tes jeux](translate-game-voice-chat.fr.md)

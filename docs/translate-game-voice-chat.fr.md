# Traducteur vocal pour jeux PC : parle avec des joueurs étrangers en vocal

*[In English](translate-game-voice-chat.md)*

Tu joues avec un coéquipier brésilien qui parle portugais, et tu ne parles que français. Avec Anyvox,
tu parles français dans ton casque et il entend du portugais ; il répond en portugais et tu entends
du français. C'est un traducteur vocal temps réel pour tes jeux PC, dans le chat vocal du jeu ou sur
Discord pendant que tu joues. **Aucun bot à inviter**, et tes coéquipiers n'installent rien.

C'est un projet jeune : des défauts sont à prévoir.

## Ce qu'il te faut

- **Windows 11**, 64 bits.
- **Un casque**, fortement conseillé : il garde la traduction et le jeu hors de ton micro.
- **Une clé Gemini** de Google, gratuite pour commencer : vois [Ta clé Gemini](gemini-key.fr.md).
- **VB-CABLE**, un câble audio virtuel, pour que tes coéquipiers entendent ta voix traduite.
  L'installateur d'Anyvox propose de l'installer.
- Un jeu ou une application vocale qui laisse **choisir son micro** : ta voix traduite arrive à tes
  coéquipiers par **CABLE Output**, le micro du câble.

## Étapes

1. [Installe Anyvox](install.fr.md), accepte VB-CABLE à la fin, puis redémarre ton ordinateur.
2. Lance le jeu, et rejoins le salon vocal : dans le jeu, ou sur Discord.
3. Dans les réglages vocaux du jeu, ou de Discord, prends **CABLE Output** comme micro. Garde ton
   vrai micro comme micro par défaut de Windows.
   Étapes pour chaque application : [Quel micro choisir](choose-microphone.fr.md).
4. Dans Anyvox, choisis le mode **Appel**, puis **Ma langue** et **Autre langue**.
5. Sous **Qui est traduit ?**, choisis **Les deux**.
6. Appuie sur le bouton rond (**Démarrer la traduction**), puis choisis dans la liste (**Quelle application traduire ?**)
   l'application où passent les voix de tes coéquipiers : Discord, ou le jeu lui-même. Appuie encore
   sur **Démarrer**.
7. Parle. La traduction arrive en quelques secondes.

Sans quitter le jeu, `Ctrl+Alt+T` démarre et arrête la traduction, et `Ctrl+Alt+P` la met en pause
et la reprend. `Ctrl+Alt+K` ouvre une petite fenêtre pour taper un mot et lire sa traduction. Tu peux
changer ces raccourcis dans Réglages > Général.

Pour lire tes coéquipiers par-dessus le jeu, active **Bandeau de sous-titres** dans Réglages > Audio,
ou appuie sur le bouton texte de la bulle flottante, et place-le sur l'écran. Si le jeu le cache en plein écran, essaie son mode fenêtré sans bordure.

Quand tu peux, passe par Discord pour le vocal : Anyvox entend toute l'application qu'il traduit, et
le son de Discord ne contient que des voix. Dans le jeu lui-même, la musique et les effets passent
avec tes coéquipiers.

## Limites

- **Délai :** la traduction arrive quelques secondes après la parole. Ça va pour s'organiser,
  expliquer ou discuter entre deux manches, mais c'est trop lent pour les annonces très rapides en
  compétitif.
- **Un à la fois :** quand plusieurs coéquipiers parlent en même temps, la traduction a du mal et
  des phrases peuvent manquer.
- **Une seule autre langue :** tu choisis une **Autre langue**, et ta voix est traduite dans
  celle-ci.
- **Ton micro :** si le jeu ne permet pas de choisir son micro, tes coéquipiers ne peuvent pas
  entendre ta voix traduite. Tu peux quand même choisir **L'autre** pour les comprendre.
- **Préviens tes coéquipiers.** Leur voix est envoyée à Google pour être traduite, et il faut leur
  accord. Vois [Confidentialité](privacy.fr.md).

## Questions fréquentes

### Mes coéquipiers doivent-ils avoir Anyvox ?

Non. Avec **Les deux**, ton ordinateur fait les deux sens : ils entendent ta voix traduite par ton
micro, et tu entends la leur dans ton casque.

### Faut-il un bot sur notre serveur Discord ?

Aucun bot à inviter. Anyvox tourne sur ton ordinateur et entend le son de Discord, ou du jeu. Rien
ne passe par un serveur d'Anyvox : le son va de ton ordinateur à Google.

### Mes coéquipiers n'entendent rien : quoi vérifier ?

Pendant qu'Anyvox traduit ta voix, le micro du jeu ou de Discord doit être **CABLE Output**. Quand
Anyvox est arrêté, remets ton vrai micro. Plus de détails dans
[Aide et problèmes connus](help.fr.md).

### Combien ça coûte ?

Anyvox est gratuit, et tu peux commencer avec une clé Gemini gratuite : son débit est limité. Avec
une clé payante, Google facture environ 2,21 $ par heure de parole continue et par sens, à ses prix
du 15 décembre 2026. Si tu traduis le jeu lui-même plutôt que Discord, sa musique et ses effets
sont envoyés en continu, ce qui coûte plus que les voix seules. Détails dans [Ta clé Gemini](gemini-key.fr.md).

## Voir aussi

- [Installer Anyvox](install.fr.md)
- [Ta clé Gemini](gemini-key.fr.md)
- [Aide et problèmes connus](help.fr.md)
- [Traduire un appel](translate-calls.fr.md)
- [Traduire une vidéo ou un live](translate-videos.fr.md)

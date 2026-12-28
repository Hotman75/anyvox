# Traduire une vidéo YouTube ou un stream Twitch en voix, en direct

*[In English](translate-videos.md)*

Un développeur japonais vient de publier une conférence d'une heure sur YouTube, sans sous-titres.
Tu lances la vidéo, puis Anyvox : le son d'origine baisse, et une voix traduite parle par-dessus dans
ton casque, à quelques secondes près. C'est un doublage en temps réel, et il marche de la même façon pour
traduire un stream Twitch ou n'importe quel live.

C'est le mode **Écouter** d'Anyvox : de quoi traduire une vidéo YouTube en français en voix, avec
des sous-titres si tu veux. Il traduit le son d'une application de ton ordinateur, quoi qu'elle joue.
C'est un projet jeune : des défauts sont à prévoir.

## Ce qu'il te faut

- **Windows 11**, 64 bits.
- **Un casque, des écouteurs** ou des haut-parleurs.
- **Une clé Gemini** de Google, gratuite pour commencer : vois [Ta clé Gemini](gemini-key.fr.md).

Aucun câble virtuel n'est nécessaire pour ce mode.

## Étapes

1. [Installe Anyvox](install.fr.md). Tu peux refuser VB-CABLE si tu veux seulement écouter.
2. Lance ta vidéo, ton stream ou ton live, dans ton navigateur ou dans son application.
3. Dans Anyvox, choisis le mode **Écouter**.
4. Choisis la langue de la vidéo dans **Son d'origine**, et la tienne dans **Traduire en**.
5. Appuie sur le bouton rond (**Démarrer la traduction**), choisis le navigateur ou l'application qui joue la vidéo dans la liste
   (**Quelle application traduire ?**), puis appuie encore sur **Démarrer**. Les applications
   apparaissent quand elles jouent du son.
6. La traduction passe dans ton casque, par-dessus l'original baissé.

Pour régler le niveau de l'original, change **Volume de l'original pendant la traduction** dans
Réglages > Audio : les effets et la musique restent audibles. **Volume de la traduction** règle la
voix traduite.

## Limites

- **Délai :** la traduction arrive quelques secondes après la parole.
- **Tout le navigateur :** Windows donne un seul volume par application, donc tous les onglets du
  navigateur baissent pendant la traduction. Garde un seul onglet qui joue du son.
- **Plusieurs voix en même temps :** quand des personnes parlent les unes sur les autres, dans un
  débat ou un stream à plusieurs, la traduction a du mal. Des phrases peuvent se mélanger ou manquer.
- **Voix :** dans ton casque, chacun garde son timbre par défaut. Quand les personnes parlent à tour
  de rôle, la traduction garde parfois un moment le timbre de la précédente. Si elle sonne faux,
  choisis une voix dans Réglages > Voix, sous **Ce que tu entends**.

## Questions fréquentes

### La vidéo doit-elle avoir des sous-titres ?

Non. Anyvox traduit ce qu'il entend, pas les sous-titres. Une vidéo sans sous-titres, ou un live que
personne n'a encore sous-titré, se traduit de la même façon.

### Ça marche avec Twitch, ou un live sur un autre site ?

Anyvox traduit le son d'une application, pas d'un site. Tout ce qui joue dans ton navigateur ou dans
une application sous Windows peut être traduit : YouTube, Twitch, un podcast, un cours, une
conférence.

### La traduction s'affiche-t-elle à l'écran ?

Si tu le veux. Dans Réglages > Audio, **Ce que je reçois** propose **Voix**, **Voix + texte** ou
**Texte**. Les phrases traduites s'affichent dans le volet de la fenêtre (**Afficher le texte**, en
haut) ou dans un **Bandeau de sous-titres** à placer sur la vidéo. Avec **Texte**, la voix traduite
se tait et l'original reste à son volume ; le prix ne change pas.

### Combien ça coûte ?

Anyvox est gratuit, et une clé Gemini gratuite suffit pour essayer. Écouter envoie le son en
continu, pauses comprises : avec une clé payante, Google facture environ 2,21 $ par heure de vidéo,
à ses prix du 15 décembre 2026. Détails dans [Ta clé Gemini](gemini-key.fr.md).

### Le son de la vidéo est-il envoyé quelque part ?

À Google seulement, pour être traduit, et rien ne passe par un serveur d'Anyvox. Vois
[Confidentialité](privacy.fr.md).

## Voir aussi

- [Installer Anyvox](install.fr.md)
- [Ta clé Gemini](gemini-key.fr.md)
- [Aide et problèmes connus](help.fr.md)
- [Traduire un appel](translate-calls.fr.md)
- [Traduire le chat vocal de tes jeux](translate-game-voice-chat.fr.md)

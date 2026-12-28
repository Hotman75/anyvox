# Confidentialité

*[In English](privacy.md)*

Mise à jour le 28 décembre 2026. Anyvox et ce site sont édités par Hotman :
[contact@hotman.fr](mailto:contact@hotman.fr).

**En bref :** les voix et les textes tapés qu'Anyvox traduit vont de ton ordinateur à Google, avec ta
propre clé. Ils ne passent jamais par l'auteur d'Anyvox, et l'app n'envoie aucune statistique.

## L'app

### Ce qui est envoyé à Google

- **La voix de toutes les personnes traduites** : la tienne, celle de l'autre, ou le son de
  l'application que tu écoutes, selon le mode. Google renvoie la voix traduite, ainsi que le
  texte de ce qui a été dit et de sa traduction.
- **Les langues et la voix choisies** et, quand tu écoutes une voix, une phrase d'exemple fournie avec
  Anyvox.
- **Les mots que tu tapes** dans le volet de texte ou dans la fenêtre flottante pour les traduire. Ils
  partent pendant que tu écris, à chaque courte pause, sans appuyer sur Entrée.
- **Ta clé Gemini**, qui dit à Google qui demande.

Google voit aussi ton adresse IP, comme pour toute connexion.

Google traite ces données selon les
[conditions de l'API Gemini](https://aistudio.google.com/docs/terms). Avec une clé gratuite, hors de
l'Espace économique européen, de la Suisse et du Royaume-Uni, Google peut s'en servir pour améliorer
ses produits, et des relecteurs humains peuvent les lire : vois le
[guide de la clé](gemini-key.fr.md#gratuite-ou-payante-). Pour le travail ou les conversations
confidentielles, prends une clé payante.

Par défaut, la voix traduite imite le timbre de la personne qui parle. Sers-t'en de façon responsable.

### Préviens les personnes à qui tu parles

Assure-toi que les personnes de l'appel savent que leur voix est envoyée à Google, et qu'elles sont
d'accord. La loi l'exige dans de nombreux pays.

### Ce qui reste sur ton ordinateur

- **Le son** n'est pas écrit sur le disque, sauf si tu le demandes : en mode Parler, avec la sortie
  Fichier, la voix traduite est gardée (60 minutes au plus) pour que tu l'enregistres ou la supprimes.
- **Le texte**, tapé ou affiché à l'écran, reste en mémoire : Anyvox ne l'écrit jamais sur le disque.
- **Ta clé** est rangée dans le coffre d'identifiants de Windows, jamais dans un fichier, et ne sert
  qu'à parler à Google.
- **Les réglages, les totaux d'usage et les journaux** restent dans `%LOCALAPPDATA%\Anyvox`. Les
  journaux ne contiennent ni son, ni texte tapé ou traduit, ni clé.
- **Le moteur d'affichage** de la fenêtre (Microsoft WebView2) garde ses propres fichiers dans
  `%LOCALAPPDATA%\io.github.hotman75.anyvox`.

En désinstallant Anyvox, coche la case qui supprime les données de l'application pour les effacer.

### Les autres connexions

L'app contacte GitHub pour lire la liste des langues et le nom du modèle : à chaque démarrage, toutes
les 12 heures pour le nom du modèle tant qu'elle tourne, et quand Google refuse le modèle. Une fois
installée, elle y cherche aussi une version plus récente, au démarrage puis chaque jour (chaque heure
tant que GitHub est injoignable) : cela se désactive dans Réglages > Général. Rien ne s'installe sans
ton accord. GitHub voit ton adresse IP, comme pour tout téléchargement.

L'app ne contacte jamais anyvox.app. Elle n'utilise pas la connexion avec un compte Google.

## Le site anyvox.app

Le site n'a ni compte, ni formulaire, ni publicité, et ne dépose aucun cookie de son côté.

- **Cloudflare** transporte les échanges entre toi et le site, et le protège : il voit donc ton adresse
  IP et les pages demandées. Il peut déposer un cookie technique s'il doit vérifier qu'une visite n'est
  pas une attaque. Vois la
  [politique de confidentialité de Cloudflare](https://www.cloudflare.com/privacypolicy/).
- **Les statistiques de visite** viennent de Cloudflare Web Analytics : page vue, site d'où tu viens,
  pays, type d'appareil, navigateur, système et temps de chargement. Cloudflare indique n'utiliser pour
  cela [ni cookie ni empreinte du navigateur](https://www.cloudflare.com/web-analytics/). Un bloqueur
  de contenu suffit pour les refuser, et le site marche pareil.
- **Le serveur** est loué chez Oracle, à Paris. Son journal technique note la date, la page, l'adresse
  IP, le navigateur et la page précédente, pour corriger les pannes et arrêter les abus. Il est
  supprimé au bout d'environ cinq semaines, onze pour les erreurs.

Les liens vers GitHub, Google et VB-Audio mènent à leurs propres sites, avec leurs propres règles.

## Tes droits

Pour savoir ce que le journal du serveur contient sur toi, le faire supprimer ou t'y opposer, écris à
[contact@hotman.fr](mailto:contact@hotman.fr). Ton message ne sert qu'à te répondre. Dans l'Union
européenne, tu peux aussi saisir l'autorité de protection des données, en France la
[CNIL](https://www.cnil.fr).

L'auteur d'Anyvox n'a accès ni à tes conversations, ni à ta clé, ni à tes réglages. Pour ce que
Google reçoit, adresse-toi à Google.

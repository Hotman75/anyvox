# Aide et problèmes connus

*[In English](help.md)*

## Dépannage

Les autres n'entendent pas ta voix traduite ? Commence par [Quel micro choisir](choose-microphone.fr.md).

| Problème | Quoi vérifier |
|---|---|
| L'autre n'entend rien | Pendant qu'Anyvox traduit ta voix, le micro de ton application d'appel doit être **CABLE Output**. Si seul l'autre est traduit, ou si Anyvox est arrêté, ce doit être ton vrai micro. Si Anyvox dit que le câble n'est pas installé, redémarre ton ordinateur après avoir installé VB-CABLE. |
| L'autre entend seulement ta vraie voix | La traduction est arrêtée, ou ne peut pas marcher (clé refusée, réseau coupé…) : ton micro passe alors tel quel. La fenêtre principale dit pourquoi. |
| Tu n'entends pas l'autre traduit | Choisis ton application d'appel en démarrant, une fois qu'elle joue du son. Ne la coupe pas et ne la baisse pas dans le mélangeur de volume de Windows. |
| L'application d'appel n'est pas dans la liste | Les applications apparaissent quand elles jouent du son : rejoins d'abord l'appel. |
| La traduction revient à l'autre | Mets un casque, ou active **Appel sans casque : couper le micro pendant la traduction** dans Réglages > Audio. |
| « Ta clé a été refusée » | Copie à nouveau la clé en entier, puis remplace-la dans Réglages > Clé Gemini. |
| « Google veut d'abord vérifier le projet de ta clé », « Google a arrêté le projet de ta clé » | La clé est bonne, c'est son projet qui n'est pas prêt : vois le [guide de la clé](gemini-key.fr.md#quand-google-refuse-une-bonne-clé). |
| « Ta limite d'utilisation est atteinte » | Attends une minute. Si cela arrive souvent, vois les limites dans le [guide de la clé](gemini-key.fr.md#limites-du-palier-gratuit). |
| Les phrases de l'autre ne s'affichent pas en texte | Dans Réglages > Audio, **Ce que je reçois** doit être sur **Voix + texte** ou **Texte**, et l'autre doit être traduit : **Les deux** ou **L'autre** en appel. |
| Tu n'entends plus la voix traduite | **Ce que je reçois** est peut-être sur **Texte** : remets la voix avec le bouton haut-parleur du volet de texte, ou dans Réglages > Audio. |
| La traduction tapée tarde à venir | Avec une clé gratuite, Google accepte peu de demandes par minute, alors Anyvox les espace. Appuie sur Entrée pour traduire tout de suite. |
| Le raccourci ne fait rien | Une autre application s'en sert peut-être : choisis-en un autre dans Réglages > Général. |

## Problèmes connus

- **Premier mot d'une session :** un mot peut être coupé ou haché au tout début.
- **Début de phrase :** Gemini envoie parfois un petit bout de phrase, puis un silence d'environ une
  seconde, avant la suite. Anyvox le joue tel quel plutôt que de retarder toutes les traductions.
- **Plusieurs personnes en même temps :** la traduction a du mal, des phrases peuvent se mélanger ou
  manquer.
- **Voix de la traduction :** quand les personnes parlent à tour de rôle, elle garde parfois un moment
  le timbre de la précédente (une voix de femme pour un homme, par exemple). Arrêter puis redémarrer
  ouvre une nouvelle session ; tu peux aussi choisir une voix dans Réglages > Voix, sous **Ce que tu
  entends**.
- **Délai :** la traduction arrive quelques secondes après la parole.
- **Redémarrage rapide :** redémarrer juste après un arrêt peut prendre environ 2 secondes.
- **Écoute d'un navigateur :** le son de tous ses onglets baisse pendant la traduction.
- **Autres câbles virtuels et mélangeurs :** si l'un d'eux est à la fois la sortie par défaut de
  Windows et le micro de ton appel, la traduction que tu entends peut partir dans l'appel. Choisis ton
  casque dans Réglages > Audio.

## Autre chose ?

Ouvre un [ticket](https://github.com/Hotman75/anyvox/issues) sur GitHub (il est public), ou écris à
[contact@hotman.fr](mailto:contact@hotman.fr). Dis ce que tu faisais, les langues, l'application et
l'heure.

Le journal `%LOCALAPPDATA%\Anyvox\logs\anyvox.log` peut aider. Il ne contient ni son, ni texte
traduit, ni clé ; relis-le avant de le partager.

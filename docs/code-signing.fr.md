# Politique de signature du code

*[In English](code-signing.md)*

Mise à jour le 21 décembre 2026.

**Free code signing provided by SignPath.io, certificate by SignPath Foundation**
(signature de code gratuite fournie par SignPath.io, certificat de la SignPath Foundation). Voir
[signpath.io](https://signpath.io) et [signpath.org](https://signpath.org).

**État.** Anyvox candidate au programme de la SignPath Foundation pour les projets open source. Tant
que le projet n'est pas accepté et que la première version signée n'est pas publiée, **les
installateurs disponibles aujourd'hui ne sont pas signés** : c'est pourquoi Windows peut afficher un
avertissement, comme l'explique le [guide d'installation](install.fr.md). Cette page décrit la
politique qui s'applique aux versions signées. Dès qu'une version est signée, sa page de version le
dit.

## D'où viennent les binaires

L'installateur est construit par GitHub Actions depuis le dépôt public
[Hotman75/anyvox](https://github.com/Hotman75/anyvox), sous [licence MIT](https://github.com/Hotman75/anyvox/blob/main/LICENSE).
Seul ce qui est construit ainsi est envoyé à la signature : rien de ce qui est construit sur un
ordinateur personnel n'est signé. Chaque version est approuvée à la main avant d'être signée.

## Rôles

Anyvox est maintenu par une seule personne, qui tient tous les rôles. Son compte GitHub est
[Hotman75](https://github.com/Hotman75).

| Rôle | Qui |
|---|---|
| Auteurs (committers) | Le mainteneur, `Hotman75`. Les changements d'autres personnes n'arrivent dans le dépôt que par une demande de fusion. |
| Relecteurs | Le mainteneur, `Hotman75`, qui relit chaque changement avant sa fusion. |
| Approbateurs | Le mainteneur, `Hotman75`, qui approuve chaque demande de signature à la main. |

L'authentification multifacteur est exigée sur les comptes qui peuvent modifier le code ou approuver
une demande de signature.

## Ce que l'installateur change sur ton ordinateur

- **Anyvox** s'installe pour ton compte Windows seulement, sans droits d'administrateur.
- **Un raccourci sur le bureau** est créé.
- **VB-CABLE**, un câble audio virtuel de [VB-Audio](https://vb-audio.com), est proposé à la fin d'une
  première installation. Si tu acceptes, Windows demande les droits d'administrateur pour lui et un
  redémarrage est proposé. Si tu refuses, rien n'est installé, et Anyvox te le reproposera dans ses
  réglages. Un VB-CABLE déjà installé n'est pas touché.
- **Mises à jour** : une fois installé, Anyvox cherche sur GitHub une version plus récente et te le
  dit. Il n'en installe une que si tu le demandes.

## Désinstaller Anyvox

Dans Windows, ouvre **Paramètres > Applications > Applications installées** et désinstalle Anyvox.
Coche la case qui supprime les données de l'application pour retirer aussi tes réglages, tes journaux
et ta clé. VB-CABLE reste en place : il se désinstalle à part. Voir le
[guide d'installation](install.fr.md).

## Confidentialité

Anyvox n'envoie aucune statistique. Ce qu'il envoie, à qui, et ce qui reste sur ton ordinateur est
décrit dans la [politique de confidentialité](privacy.fr.md).

# Ta clé Gemini

*[In English](gemini-key.md)*

Anyvox traduit avec Gemini, de Google. Il lui faut une clé : un long code qui dit à Google qui
demande. Tu la crées toi-même, et elle reste à toi.

Les pages de Google changent. Ce guide a été vérifié d'après la documentation de Google le
15 décembre 2026 ; si un bouton a bougé, le
[guide officiel](https://aistudio.google.com/docs/api-key) a raison.

## Gratuite ou payante ?

| | Clé gratuite | Clé payante |
|---|---|---|
| Coût | Rien à payer tant que le projet n'a pas de facturation | Environ 2,21 $ par heure de parole continue et par sens (voir [Cost](../README.md#cost), en anglais) |
| Limites | Plus basses | Plus élevées |
| Tes données | Hors de l'EEE, de la Suisse et du Royaume-Uni : Google peut s'en servir pour améliorer ses produits, et des relecteurs humains peuvent les lire | Pas utilisées pour améliorer les produits de Google ; gardées un temps limité, pour détecter les abus et pour des obligations légales |
| Convient pour | Essayer Anyvox | L'usage régulier, le travail, les conversations confidentielles |

Dans l'Espace économique européen (EEE), en Suisse et au Royaume-Uni, Google indique que les
conditions de données du palier payant s'appliquent même à l'usage gratuit. Ses conditions limitent
aussi les services qu'on peut y proposer sans le palier payant. Lis les
[conditions de l'API Gemini](https://aistudio.google.com/docs/terms) pour ta situation : **dans le
doute, prends une clé payante.** Google demande aussi d'avoir au moins 18 ans.

Tu peux enregistrer une clé de chaque type dans Anyvox, et passer de l'une à l'autre dans
Réglages > Clé Gemini.

## Créer une clé

1. Ouvre [aistudio.google.com/apikey](https://aistudio.google.com/apikey).
2. Connecte-toi avec ton compte Google. Aucune carte bancaire n'est demandée.
3. La première fois, accepte les conditions de Google. Google AI Studio crée ensuite un projet et
   une première clé pour toi.
4. Si une clé est déjà listée, prends-la. Sinon, clique sur **Create API key** (« Créer une clé
   API » si la page est en français) ; si on te demande un projet, garde celui proposé.
5. Copie la clé en entier avec le bouton de copie à côté d'elle.
6. Dans Anyvox, colle-la dans le champ **Clé Gemini**, puis clique sur **Vérifier et enregistrer**.
   Anyvox la vérifie auprès de Google avant de l'enregistrer.

Si tu utilises déjà Google Cloud, AI Studio peut ne pas te créer de projet : crées-en un ou
importe-le depuis sa page **Projects**, puis crée la clé dedans.

**Ta clé est comme un mot de passe.** Ne la partage jamais, et ne la montre ni dans une capture
d'écran ni dans un fichier public. Anyvox la range dans le coffre d'identifiants de Windows. Si elle
fuite, supprime-la dans Google AI Studio et crées-en une autre.

## Limites du palier gratuit

- À la dernière lecture, le palier gratuit acceptait 20 000 jetons d'entrée par minute pour ce
  modèle, sans limite par jour indiquée. Un sens de parole continue en utilise environ 1 500 par
  minute.
- Les textes tapés passent par un autre modèle, qui a sa propre limite : 15 demandes par minute,
  mesurées le 28 décembre 2026. Anyvox les espace quand tu tapes beaucoup.
- Les limites s'appliquent au **projet**, pas à la clé : une deuxième clé dans le même projet
  n'ajoute rien.
- Google peut les changer. Les tiennes sont affichées sur
  [aistudio.google.com/rate-limit](https://aistudio.google.com/rate-limit).
- Au-delà d'une limite, Google refuse de traduire jusqu'à son renouvellement. En appel, ta vraie
  voix passe en attendant.

## Passer au palier payant

1. Ouvre [aistudio.google.com/apikey](https://aistudio.google.com/apikey).
2. À côté de ton projet, clique sur **Set up billing**.
3. Confirme ton pays, puis saisis tes coordonnées et ton moyen de paiement, ou choisis un compte de
   facturation existant.
4. Choisis comment payer. Les nouveaux comptes prépaient en général du crédit (**Prepay**), à partir
   de 5 $ ; Google peut aussi proposer **Postpay**.
5. Ta clé utilise maintenant le palier payant : la même continue de fonctionner. Dans Anyvox,
   ajoute-la comme clé **payante** dans Réglages > Clé Gemini, pour voir le coût estimé. Si cette clé
   est enregistrée comme clé **gratuite** dans Anyvox, supprime-la de cet emplacement : Anyvox
   n'afficherait pas son coût.

Bon à savoir avant de payer :

- **La facturation s'applique à tout le projet :** toutes ses clés deviennent payantes. Pour garder
  aussi une clé gratuite, crée-la dans un autre projet, sans facturation.
- **Le crédit prépayé** expire au bout de 12 mois et n'est pas remboursable. Quand le solde atteint
  zéro, tous les projets de ce compte de facturation s'arrêtent ; ils ne repassent pas au gratuit.
- **Le rechargement automatique** est facultatif : laisse-le désactivé si tu veux que le crédit soit
  une limite ferme.
- Dans Anyvox, Réglages > Usage peut te prévenir à un certain montant, et arrêter la traduction à un
  montant mensuel. Ses chiffres sont des estimations : c'est la facture de Google qui compte.

## Déjà abonné à Google AI Pro ou Ultra ?

La [page des abonnements](https://aistudio.google.com/docs/google-ai-plans) de Google, lue le
16 décembre 2026, indique qu'ils incluent chaque mois du crédit pour l'API Gemini : 10 $ avec Pro,
40 $ ou 100 $ avec Ultra. Ce crédit paie une clé **payante**, y compris dans Anyvox.

1. Dans [Google AI Studio](https://aistudio.google.com), clique sur **Claim monthly credits** (ou
   **Redeem credits**) dans le menu de gauche, et choisis le projet de ta clé.
2. Configure la facturation si ce n'est pas fait. Avec **Prepay**, Google demande un premier
   paiement d'au moins 5 $.
3. Accepte les conditions de Google, et laisse cochée l'application automatique des prochains
   crédits.

Bon à savoir :

- Google utilise ce crédit avant ton solde prépayé, mais le met en pause si ce solde atteint zéro.
- Le crédit de chaque mois dure 12 mois. Il est réservé à l'abonné principal, avec un compte Google
  personnel : les membres de la famille et Google AI Plus n'y ont pas droit.
- 10 $ représentent environ quatre heures et demie de parole continue dans un sens, moitié moins si
  les deux côtés sont traduits.
- Anyvox ne connaît pas ce crédit : il affiche le coût avant déduction. Ton crédit restant est sur
  la page **Billing** (facturation) de Google AI Studio.

## Quand Google refuse une bonne clé

- **« Google veut d'abord vérifier le projet de cette clé » :** sur la page
  [Projects](https://aistudio.google.com/projects) (Projets) de Google AI Studio, clique sur
  **Verify project** et scanne le code avec un téléphone Android ou un iPhone, puis réessaie dans
  Anyvox. Configurer la facturation du projet marche aussi, sans vérification.
- **« Google a arrêté le projet de cette clé » :** le crédit prépayé est peut-être épuisé. Vérifie
  la facturation du projet dans Google AI Studio.

Pages officielles : [tarifs](https://aistudio.google.com/docs/pricing),
[facturation](https://aistudio.google.com/docs/billing),
[limites](https://aistudio.google.com/docs/rate-limits).

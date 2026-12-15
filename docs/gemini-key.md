# Your Gemini key

*[En français](gemini-key.fr.md)*

Anyvox translates with Gemini, from Google. It needs a key: a long code that tells Google who is
asking. You create it yourself, and it stays yours.

Google's pages change. This guide was checked against Google's documentation on 2026-12-15; if a
button has moved, the [official guide](https://aistudio.google.com/docs/api-key) is right.

## Free or paid?

| | Free key | Paid key |
|---|---|---|
| Cost | Nothing to pay while the project has no billing | About $2.21 per hour of continuous speech, per direction (see [Cost](../README.md#cost)) |
| Limits | Lower | Higher |
| Your data | Outside the EEA, Switzerland and the UK: Google may use it to improve its products, and human reviewers may read it | Not used to improve Google's products; kept for a limited time, to detect abuse and for legal obligations |
| Suited to | Trying Anyvox | Regular use, work, confidential conversations |

In the European Economic Area (EEA), Switzerland and the United Kingdom, Google states that the data
terms of the paid tier apply even to free use. Its terms also restrict which services may be offered
to users there without the paid tier. Read the
[Gemini API terms](https://aistudio.google.com/docs/terms) for your situation: **when in doubt, use
a paid key.** Google also requires you to be at least 18.

You can store one of each in Anyvox, and switch between them in Settings > Gemini key.

## Create a key

1. Open [aistudio.google.com/apikey](https://aistudio.google.com/apikey).
2. Sign in with your Google account. No credit card is asked.
3. The first time, accept Google's terms. Google AI Studio then creates a project and a first key
   for you.
4. If a key is already listed, use it. Otherwise click **Create API key**; if you are asked for a
   project, keep the one offered.
5. Copy the whole key with the copy button next to it.
6. In Anyvox, paste it in the **Gemini key** field, then click **Check and save**. Anyvox checks it
   with Google before saving it.

If you already use Google Cloud, AI Studio may not create a project for you: create or import one
from its **Projects** page, then create the key in it.

**Your key is like a password.** Never share it, nor show it in a screenshot or a public file.
Anyvox keeps it in the Windows Credential Manager. If it leaks, delete it in Google AI Studio and
create another one.

## Limits of the free tier

- When last read, the free tier accepted 20,000 input tokens per minute for this model, with no
  daily limit listed. One direction of continuous speech uses about 1,500 per minute.
- Limits apply to the **project**, not to the key: a second key in the same project adds nothing.
- Google may change them. Yours are shown on
  [aistudio.google.com/rate-limit](https://aistudio.google.com/rate-limit).
- Past a limit, Google refuses to translate until it renews. In a call, your real voice passes
  through meanwhile.

## Switch to the paid tier

1. Open [aistudio.google.com/apikey](https://aistudio.google.com/apikey).
2. Next to your project, click **Set up billing**.
3. Confirm your country, then enter your contact and payment details, or choose an existing billing
   account.
4. Choose how to pay. New accounts usually prepay credit (**Prepay**), from $5; Google may also
   offer **Postpay**.
5. Your key now uses the paid tier: the same one keeps working. In Anyvox, add it as your **paid**
   key in Settings > Gemini key, so that the app shows the estimated cost.

Good to know before paying:

- **Billing applies to the whole project:** all its keys become paid. To keep a free key too,
  create it in another project, without billing.
- **Prepaid credit** expires after 12 months and is not refundable. When the balance reaches zero,
  all the projects of that billing account stop; they do not fall back to the free tier.
- **Automatic reload** is optional: leave it off if you want the credit to be a hard limit.
- In Anyvox, Settings > Usage can warn you at an amount, and stop translating at a monthly one.
  Its figures are estimates: Google's bill is what counts.

Official pages: [prices](https://aistudio.google.com/docs/pricing),
[billing](https://aistudio.google.com/docs/billing),
[limits](https://aistudio.google.com/docs/rate-limits).

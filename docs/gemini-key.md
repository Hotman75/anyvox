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
- Typed texts use another model, with its own limit: 15 requests per minute when measured on
  2026-12-28. Anyvox spaces them out when you type a lot.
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
   key in Settings > Gemini key, so that the app shows the estimated cost. If this key is
   saved as your **free** key in Anyvox, delete it there: Anyvox would not show its cost.

Good to know before paying:

- **Billing applies to the whole project:** all its keys become paid. To keep a free key too,
  create it in another project, without billing.
- **Prepaid credit** expires after 12 months and is not refundable. When the balance reaches zero,
  all the projects of that billing account stop; they do not fall back to the free tier.
- **Automatic reload** is optional: leave it off if you want the credit to be a hard limit.
- In Anyvox, Settings > Usage can warn you at an amount, and stop translating at a monthly one.
  Its figures are estimates: Google's bill is what counts.

## Already a Google AI Pro or Ultra subscriber?

Google's [plans page](https://aistudio.google.com/docs/google-ai-plans), read on 2026-12-16, states
that these plans include monthly credit for the Gemini API: $10 with Pro, $40 or $100 with Ultra.
The credit pays for a **paid** key, in Anyvox too.

1. In [Google AI Studio](https://aistudio.google.com), click **Claim monthly credits** (or
   **Redeem credits**) in the left menu, and choose the project of your key.
2. Set up billing if it is not done. With **Prepay**, Google asks for a first payment of at least
   $5.
3. Accept Google's terms, and leave the automatic application of future credits checked.

Good to know:

- Google uses this credit before your prepaid balance, but pauses it if that balance reaches zero.
- Each month's credit lasts 12 months. It is for the main subscriber, on a personal Google account:
  family members and Google AI Plus are not eligible.
- $10 is about four and a half hours of continuous speech in one direction, half that when both
  sides are translated.
- Anyvox does not know about this credit: it shows the cost before it is deducted. Your remaining
  credit is on the **Billing** page of Google AI Studio.

## When Google refuses a good key

- **"Google wants to verify this key's project first":** on the
  [Projects](https://aistudio.google.com/projects) page of Google AI Studio, click **Verify
  project** and scan the code with an Android phone or an iPhone, then try again in Anyvox. Setting
  up billing for the project also works, without verification.
- **"Google has stopped this key's project":** the prepaid credit may be used up. Check the
  project's billing in Google AI Studio.

Official pages: [prices](https://aistudio.google.com/docs/pricing),
[billing](https://aistudio.google.com/docs/billing),
[limits](https://aistudio.google.com/docs/rate-limits).

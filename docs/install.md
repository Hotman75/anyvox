# Install and try Anyvox

*[En français](install.fr.md)*

Anyvox translates voices live on Windows: a video, a stream or a call. It is a **young project**:
expect rough edges.

You need **Windows 11** (64-bit), **headphones**, and a **Google account** (18 or older) to create
your Gemini key.

## 1. Download

[Download Anyvox](https://anyvox.app/download). The same file is on GitHub, in the
[releases](https://github.com/Hotman75/anyvox/releases), under **Assets**.

The signing policy is on the [code signing policy](code-signing.md) page.

Optional, recommended: check the file. In PowerShell, in the folder of the download, run
`Get-FileHash Anyvox_*_x64-setup.exe`. The result must match the `SHA256SUMS.txt` of the same version
on GitHub (capital or small letters make no difference).

## 2. Install

1. Run the downloaded file. Anyvox is installed for your Windows account only, without administrator
   rights.
2. Windows may show "Windows protected your PC", because Anyvox is not signed with a paid
   certificate. If the file does come from one of the two links above and, if you checked it, the
   SHA-256 matches, click **More info**, then **Run anyway**. Otherwise, do not run it.

   ![The "Windows protected your PC" warning, with the More info link (screenshot in French)](images/smartscreen-1.fr.png)
   ![The same warning after the click: the file name, Anyvox_0.2.1_x64-setup.exe, and the Run anyway button (screenshot in French)](images/smartscreen-2.fr.png)

3. At the end, Anyvox offers to install **VB-CABLE**, which carries your translated voice into your
   calls. Accept Windows' permission request, then restart your computer when asked. You can refuse
   if you only want to listen to a translation.

If you refused VB-CABLE, the **Install VB-CABLE** button in Settings > Audio does the same. If that
fails, download it from [vb-audio.com/Cable](https://vb-audio.com/Cable/), extract the whole archive,
run the setup program as administrator, then restart your computer.

VB-CABLE is a donationware by [VB-Audio](https://vb-audio.com) (www.vb-cable.com). It is a separate
product, not covered by Anyvox's licence: the installer carries VB-Audio's own package, unchanged. If
you find it useful, please consider supporting its author.

## 3. Create your Gemini key

At first start, Anyvox asks for your languages, then your key: follow the
[key guide](gemini-key.md). Everyone creates their own; never share it. Anyvox then lets you hear your
translated voice before your first call.

## 4. Try it

- **A video** (the simplest, no cable needed): play a video in a foreign language, choose the
  **Listen** tab, both languages, then **Start** and the application playing the video.
- **A call, to understand the other person**: join the call, choose **Call** and **The other**,
  then **Start** and your call app.
- **A call, to be understood too**: choose **Both**. In the audio settings of your call app, choose
  **CABLE Output** as the microphone, and keep your real microphone as the Windows default one.

The cable carries sound only while Anyvox translates your voice: choose your real microphone again
for calls without Anyvox, or when only the other person is translated. Every app step by step:
[Which microphone to choose](choose-microphone.md).

The translation arrives a few seconds after the speech: this is normal.

**Tell the people in the call**: their voice is sent to Google to be translated, and they must agree.

Anyvox tells you when a new version is available, and installs it only if you ask.

## A problem?

See the [help and known issues](help.md).

## Remove Anyvox

In Windows, open **Settings > Apps > Installed apps**. Your settings and your key are kept, unless you
tick the box that deletes the application data. VB-CABLE stays in place: it is removed separately.

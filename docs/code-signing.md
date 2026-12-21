# Code signing policy

*[En français](code-signing.fr.md)*

Updated on 21 December 2026.

**Free code signing provided by SignPath.io, certificate by SignPath Foundation.**
See [signpath.io](https://signpath.io) and [signpath.org](https://signpath.org).

**Status.** Anyvox is applying to the SignPath Foundation programme for open source projects. Until
the project is accepted and the first signed version is published, **the installers available today
are not signed**: this is why Windows may show a warning, as explained in the
[installation guide](install.md). This page describes the policy that applies to the signed versions.
Once a version is signed, its release says so.

## Where the binaries come from

The installer is built by GitHub Actions from the public repository
[Hotman75/anyvox](https://github.com/Hotman75/anyvox), under the [MIT licence](https://github.com/Hotman75/anyvox/blob/main/LICENSE).
Only what is built this way is sent for signing: nothing built on a personal computer is signed.
Each version is approved by hand before it is signed.

## Roles

Anyvox is maintained by one person, who holds every role. Their GitHub account is
[Hotman75](https://github.com/Hotman75).

| Role | Who |
|---|---|
| Authors (committers) | The maintainer, `Hotman75`. Changes from other people reach the repository only through a pull request. |
| Reviewers | The maintainer, `Hotman75`, who reviews every change before it is merged. |
| Approvers | The maintainer, `Hotman75`, who approves each signing request by hand. |

Multi-factor authentication is required on the accounts that can change the code or approve a
signing request.

## What the installer changes on your computer

- **Anyvox** is installed for your Windows account only, without administrator rights.
- **A desktop shortcut** is created.
- **VB-CABLE**, a virtual audio cable from [VB-Audio](https://vb-audio.com), is offered at the end of
  a first installation. If you accept, Windows asks for administrator rights for it and a restart is
  offered. If you refuse, nothing is installed, and Anyvox offers it again in its settings. An
  existing VB-CABLE is left alone.
- **Updates**: once installed, Anyvox checks GitHub for a newer version and tells you. It installs one
  only if you ask.

## Removing Anyvox

In Windows, open **Settings > Apps > Installed apps** and uninstall Anyvox. Tick the box that
deletes the application data to also remove your settings, your logs and your key. VB-CABLE stays in
place: it is removed separately. See the [installation guide](install.md#remove-anyvox).

## Privacy

Anyvox sends no statistics. What it sends, to whom, and what stays on your computer is described in
the [privacy policy](privacy.md).

# Security policy

Hexa is a local, offline password vault. It has not undergone an independent security audit. Automated tests and emulator results are not a substitute for one.

## Reporting a vulnerability

Do not post passwords, real vaults, keys, recovery material or an exploit exposing someone else's data in a public issue.

Use the repository's **Security → Advisories → Report a vulnerability** option when private vulnerability reporting is enabled. If that option is unavailable, request a private contact channel from a maintainer without publishing exploit details. A maintainer must enable this GitHub feature after creating the remote repository; no security mailbox is configured in this source tree.

Include affected versions/platforms, impact, reproduction steps using synthetic data, and any proposed mitigation. Response times are best effort; no security support SLA is promised.

## Boundaries

- A master password encrypts the vault. There is no server, account or password-recovery service.
- The vault does not protect against a compromised OS, root/admin access, malicious keyboards, process memory inspection or screen capture by privileged software.
- Android pattern unlock is optional convenience authentication. Its attempt budget is enforced by the app, not hardware. Keep the master password; disable pattern unlock if the device's security is in doubt.
- Clipboard sensitivity flags and timed clearing are best effort and depend on the OS.
- Old exported backups retain their old master password. Changing the current password does not revoke copies of older files.
- Uninstalling Android removes app-private data. Export an encrypted backup first. Windows uninstall intentionally preserves the vault data directory.

Use local storage for backups. The app cannot prevent the OS or other installed software from syncing a file after export.

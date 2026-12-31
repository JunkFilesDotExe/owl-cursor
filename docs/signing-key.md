# The key that signs updates

The owl installs an update only if it was signed with the owner's private key. Making that key takes a few minutes, once, on the owner's own PC.

1. In PowerShell, install [minisign](https://jedisct1.github.io/minisign/): `winget install jedisct1.minisign`. Then open a new PowerShell window.
2. Make the key: `minisign -G -p owl-update.pub -s owl-update.key`. It asks for a password. Pick a new one and keep it somewhere safe.
3. Copy the private key: `Get-Content owl-update.key -Raw | Set-Clipboard`
4. On GitHub, open the repository's **Settings > Secrets and variables > Actions > New repository secret**. Name it `MINISIGN_SECRET_KEY` and paste.
5. Add a second secret, `MINISIGN_PASSWORD`, with the password.
6. Put the contents of `owl-update.pub` into `assets/update-key.pub`. This one is public.
7. Keep a copy of `owl-update.key` somewhere offline.

Never show anyone `owl-update.key` or its password, not even whoever works on the code. Whoever has both can send a program to everybody's PC. If the key is lost, owls that are out there stay on their version until people download a new one by hand.

Every release after that is signed on GitHub, and a release that the owl would refuse is not published.

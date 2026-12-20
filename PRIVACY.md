# Privacy Policy — GreenPrism Launcher

*Last updated: December 20, 2026*

GreenPrism Launcher is an open-source desktop launcher for Minecraft: Java Edition. Your privacy matters, and this policy explains clearly how data is handled.

## 1. Data we collect

GreenPrism Launcher does **not** run any telemetry, analytics, crash-reporting servers, or developer-operated backend. We do not collect, store, or transmit your personal data or Minecraft credentials to ourselves or any third party.

## 2. Microsoft & Minecraft authentication

When you sign in with your Microsoft account, GreenPrism uses the official **Microsoft OAuth 2.0 (Authorization Code Flow with PKCE using a local `http://localhost` redirect, with Device Code Flow as an optional fallback)** directly from your computer against official Microsoft, Xbox Live, and Mojang endpoints:

- `login.microsoftonline.com` (OAuth 2.0 authorization, code exchange, and token refresh)
- `user.auth.xboxlive.com` / `xsts.auth.xboxlive.com` (Xbox Live authentication)
- `api.minecraftservices.com` (Minecraft login and ownership/profile verification)

Your Microsoft password is **never** entered into or seen by GreenPrism Launcher.

## 3. Local storage

Session tokens (access token and refresh token), account metadata (username, UUID, skin URL), instances, and settings are stored **locally on your computer** in:

```
%USERPROFILE%\.greenprism_launcher\config.json
```

You can delete your stored account and tokens at any time by signing out inside the launcher's **Profiles** window or by deleting the folder above.

## 4. Other external services

The launcher communicates directly with the following services only when you use their features:

- **Mojang / Microsoft** (`launchermeta.mojang.com`, `piston-data.mojang.com`, `resources.download.minecraft.net`) — downloading Minecraft game files and assets.
- **Mod loaders** (Fabric, Quilt, Forge, NeoForge) — downloading loader libraries.
- **Modrinth** (`api.modrinth.com`) & **CurseForge** (`api.curseforge.com`) — searching and downloading mods, resource packs, shaders, data packs, and modpacks.
- **GitHub** (`api.github.com`) — checking for new launcher releases.
- **mclo.gs** (`api.mclo.gs`) — only when you explicitly click the button to upload a crash log for sharing.
- **Skin preview hosts** (`mc-heads.net`, `minotar.net`, Mojang textures CDN) — displaying player skin heads when a direct texture URL is not cached.
- **Discord** (local IPC only, optional) — showing Rich Presence status when Discord is running on your PC; can be turned off in Settings.

## 5. Contact

If you have questions about this Privacy Policy, please open an issue in the GitHub repository:
https://github.com/d0nhay/GreenPrism/issues

---

*NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.*

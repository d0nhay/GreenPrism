<p align="center">
  <img src="ui/banner.png" alt="GreenPrism Launcher" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Rust-Tauri%20v2-orange?logo=rust&logoColor=white" alt="Rust + Tauri v2" />
  <img src="https://img.shields.io/badge/Version-1.3.0-1bd96a" alt="v1.3.0" />
  <img src="https://img.shields.io/badge/License-MIT-1bd96a" alt="MIT License" />
</p>

<p align="center">
  🇷🇺 <b>Русский</b> · 🇬🇧 <a href="README.en.md">English</a>
</p>

Лёгкий и быстрый лаунчер Minecraft для Windows на Rust и Tauri. Весит ~6.5 МБ, открывается моментально и не грузит систему.

## Что умеет

- **Все загрузчики:** Vanilla, Fabric, Quilt, Forge и NeoForge. Нужную Java лаунчер докачает сам, а загрузчик или его версию можно поменять в любой момент — миры, конфиги и ресурспаки не пропадут.
- **Моды и сборки:** поиск и установка с Modrinth и CurseForge (моды, ресурспаки, шейдеры, датапаки и модпаки). Сам подтягивает нужные библиотеки и обновляет моды в один клик.
- **Импорт и экспорт:** просто перетащи `.mrpack`, архив с CurseForge или обычный `.zip` с модами в окно лаунчера. Свою сборку можно так же легко запаковать в `.mrpack` и скинуть другу.
- **Помощь при вылетах:** если игра крашнулась, лаунчер посмотрит лог и подскажет причину (мало RAM, не та Java, забытая зависимость или проблемный мод), даст отключить виновный мод или загрузить лог на `mclo.gs`.
- **Аккаунты и скины:** официальный вход через Microsoft (OAuth 2.0) для лицензии Minecraft: Java Edition, оффлайн-профили (после входа в Microsoft-аккаунт) и 3D-просмотр скина прямо в лаунчере.
- **Удобные мелочи:** клонирование сборок, бэкапы миров в `.zip`, галерея скриншотов с копированием в буфер, проверка онлайна сервера, свои настройки RAM / Java / разрешения окна под каждую сборку.
- **Кастомизация:** несколько тем, свой фон (включая GIF) с размытием и затемнением, и статус игры в Discord.

## Скачать

Готовый `GreenPrism.exe` лежит в разделе [Releases](https://github.com/d0nhay/GreenPrism/releases) — просто скачай и запускай, установка не нужна.

## Сборка из исходников

Понадобятся [Rust](https://rustup.rs/) и [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (галочка *Desktop development with C++*).

```bash
git clone https://github.com/d0nhay/GreenPrism.git
cd GreenPrism
```

Запусти **`2_BUILD_RELEASE.bat`** — он соберёт проект и положит готовый **`GreenPrism.exe`** в корень папки.

## CurseForge

В готовых релизах поиск по CurseForge работает сразу. Если собираешь лаунчер сам, Modrinth работает без ключей, а для CurseForge можно просто вставить свой API-ключ в настройках (или положить его в `src-tauri/local_secrets.txt` по примеру `src-tauri/local_secrets.example.txt`).

## Где хранятся файлы

Все сборки, настройки и файлы игры лежат в `%USERPROFILE%\.greenprism_launcher`.

## Лицензия и приватность

[MIT](LICENSE) · [Privacy Policy](PRIVACY.md)

---

**NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**

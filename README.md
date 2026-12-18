<p align="center">
  <img src="ui/banner.png" alt="GreenPrism Launcher" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Rust-Tauri%20v2-orange?logo=rust&logoColor=white" alt="Rust + Tauri v2" />
  <img src="https://img.shields.io/badge/Version-1.0.1-1bd96a" alt="v1.0.1" />
  <img src="https://img.shields.io/badge/License-MIT-1bd96a" alt="MIT License" />
</p>

Быстрый и лёгкий лаунчер Minecraft для Windows, переписанный на **Rust + Tauri v2** (один автономный `.exe` размером ~6,5 МБ, мгновенный старт, минимальное потребление ОЗУ и настоящая многопоточная загрузка). Поддерживает все популярные загрузчики, каталоги **Modrinth** и **CurseForge**, авторизацию **Ely.by**, **Discord Rich Presence** и встроенный анализатор крашей **GreenPrism Rescue**.

## Основные возможности

- **Нативный Rust + Tauri v2**: один лёгкий `.exe` без Python/PyInstaller, старт без белой вспышки, асинхронная загрузка файлов (`tokio` + `reqwest`) и параллельный разбор модов (`rayon`).
- **Все загрузчики из коробки**: Vanilla, Fabric, Quilt, Forge и NeoForge — создание сборок, автозагрузка JVM-рантайма Mojang и смена загрузчика/версии без потери миров, конфигов и ресурспаков.
- **Каталоги модов и модпаков**: поиск и установка модов, ресурспаков, шейдеров, датапаков и сборок с **Modrinth** и **CurseForge**, выбор конкретной версии, автоматическая докачка зависимостей и обновление всех модов в один клик по SHA-1.
- **Импорт и экспорт сборок**: поддержка `.mrpack` (Modrinth), архивов CurseForge (`manifest.json`) и обычных `.zip` с модами (включая нативный Drag & Drop), а также экспорт своей сборки в `.mrpack`.
- **GreenPrism Rescue**: локальный анализ крашей после аварийного завершения игры (нехватка RAM, версия Java, зависимости, конфликты Mixin, ошибки OpenGL/драйвера), безопасное отключение проблемного мода (`.disabled`) и выгрузка лога на `mclo.gs`.
- **Аккаунты и 3D-скины**: оффлайн-профили и вход через **Ely.by** (включая 2FA и автоматический `authlib-injector`), встроенный 3D-просмотр скина.
- **Управление сборками**: клонирование, менеджер миров с `.zip`-бэкапами, галерея скриншотов с копированием в буфер обмена Windows, живой TCP SLP-пинг сервера, индивидуальные настройки RAM / Java / JVM-аргументов / разрешения окна.
- **Интерфейс и интеграции**: безрамочное окно с плавным ресайзом, цветовые темы, кастомный фон (включая GIF) с затемнением и размытием, **Discord Rich Presence**.

## Требования для сборки из исходников

- Windows 10 / 11 (x64) с Microsoft Edge WebView2 Runtime (встроен в Windows 11)
- [Rust (`rustup`)](https://rustup.rs/)
- [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (*Desktop development with C++*)

## Сборка из исходников

```bash
git clone https://github.com/d0nhay/GreenPrism.git
cd GreenPrism
```

Запустите **`2_BUILD_RELEASE.bat`** — скрипт выполнит `cargo build --release` в `src-tauri` и скопирует готовый бинарник в **`GreenPrism.exe`**.

Либо вручную:

```bash
cd src-tauri
cargo build --release
```

Для запуска готового лаунчера откройте **`1_START.bat`** или **`GreenPrism.exe`**.

## Ключ CurseForge API

В готовых сборках из **GitHub Releases** (если задан секрет репозитория `CF_API_KEY`) каталоги Modrinth и CurseForge работают сразу из коробки — ключ обфусцируется на этапе компиляции в `build.rs`.

При сборке **из исходников** поиск по Modrinth работает без ключей, а для CurseForge можно:
- указать свой ключ прямо в настройках лаунчера, **или**
- задать переменную окружения `GREENPRISM_CF_API_KEY`, **или**
- скопировать `src-tauri/local_secrets.example.txt` в `src-tauri/local_secrets.txt` и вписать ключ туда (`local_secrets.txt` добавлен в `.gitignore` и не попадает в репозиторий).

## Данные лаунчера

Лаунчер хранит настройки, сборки, аккаунты и файлы Minecraft в `%USERPROFILE%\.greenprism_launcher` (полная совместимость с предыдущей Python-версией).

## Лицензия

Проект распространяется под лицензией [MIT](LICENSE).

---

*Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.*

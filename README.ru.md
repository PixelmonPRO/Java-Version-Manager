<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="Java Version Manager" width="100%">
  </picture>
</h1>

<p align="center"><strong>Выберите Java для одной команды, проекта или учётной записи Windows.</strong></p>

<p align="center">
  <a href="CHANGELOG.md"><img alt="Windows x64 · 2.0.0" src="https://img.shields.io/badge/Windows_x64-2.0.0-13836f"></a>
  <a href="https://github.com/PixelmonPRO/Java-Version-Manager/actions/workflows/ci.yml"><img alt="Windows CI" src="https://github.com/PixelmonPRO/Java-Version-Manager/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/PixelmonPRO/Java-Version-Manager/releases"><img alt="Загрузки всех выпусков" src="https://img.shields.io/github/downloads/PixelmonPRO/Java-Version-Manager/total?color=13836f&amp;label=all%20downloads"></a>
  <a href="ADDITIONAL-TERMS.txt"><img alt="AGPL-3.0-only + §7" src="https://img.shields.io/badge/license-AGPL--3.0%20%2B%20%C2%A77-375d82"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Русский</strong> · <a href="docs/README.md#пользователям">Документация</a> · <a href="docs/releases/2.0.0.md">Что&nbsp;нового</a><br>
  <a href="docs/RELEASE.md"><strong>Собрать&nbsp;2.0.0</strong></a> · <a href="https://github.com/PixelmonPRO/Java-Version-Manager/releases">Все&nbsp;выпуски</a> · <a href="https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x">Архив&nbsp;1.x</a>
</p>

<p align="center">Windows x64 · Установщик или переносимая версия · Java устанавливается отдельно</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/manager-ru.png">
  <img src="docs/images/manager-ru-light.png" width="100%" alt="Выбрана GraalVM 21. Системные метки PATH и JAVA_HOME остаются у Zulu 8.">
</picture>

## Как попробовать Java 21 и сохранить текущую версию

1. На [странице выпусков](https://github.com/PixelmonPRO/Java-Version-Manager/releases) найдите **v2.0.0** и скачайте установщик `Java-Version-Manager-2.0.0-setup-x64.exe` или переносимый `Java-Version-Manager-2.0.0-windows-x64.zip` вместе с файлом `.sha256`. Если v2.0.0 ещё нет в списке, доступна [сборка из исходников](docs/RELEASE.md). Для архивной версии откройте [инструкцию по скачиванию 1.x](docs/legacy/README.md).
2. [Проверьте SHA-256](packaging/windows/START-RU.txt). Запустите установщик и выберите ярлыки или распакуйте ZIP целиком и откройте **java-manager.exe**. Исполняемые файлы без цифровой подписи.
3. Нажмите **Ctrl+F**, введите `21` и выберите JDK. Если такой версии ещё нет, откройте **Каталог** через **Ctrl+4** и установите её.
4. Нажмите **Открыть терминал** и выполните `java -version`. Выбранная версия действует только в этом терминале и запущенных из него программах. Когда закончите, закройте окно.

<details>
<summary><strong>Демонстрация за 12 секунд</strong> · Поиск JDK и проверка изменений перед применением</summary>

![Поиск GraalVM 21, выбор версии, просмотр будущих значений переменных и отмена](docs/images/switch-ru.gif)

В плане видно, какая Java окажется первой в PATH. В примере изменения отменяются клавишей Esc.

</details>

## Где использовать выбранную Java

| Выбор | Что изменится |
| --- | --- |
| **Ctrl+Enter** · Терминал | В «Установках» откроется новая консоль с выбранной Java. Остальные окна сохранят свою версию. |
| **Ctrl+3** · Проект | Путь сохранится в `.java-version`. [SDK среды разработки](docs/IDE.md) настраивается отдельно. |
| **Ctrl+P** · PATH | Менеджер предложит поставить папку `bin` в начало пользовательского PATH. |
| **Ctrl+E** · Основная Java | Выберите, какие переменные изменить — `JAVA_HOME`, `JDK_HOME` или PATH. **Ctrl+7** открывает восстановление. |

**Команда java всё ещё запускает старую версию?** Системный PATH может иметь приоритет. Откройте **Диагностику** через **Ctrl+2** и проверьте, какой файл Windows находит первым. [Как работает выбор Java](docs/ACTIVATION.md).

## Установка и обновления

![Поставщики в каталоге — Temurin, Zulu, Corretto, Liberica, GraalVM и GraalVM CE](docs/images/vendors.svg)

| [Каталог](docs/images/catalog-ru.png) | [Обновления](docs/images/updates-ru.png) | [План изменений](docs/images/environment-ru.png) |
| :---: | :---: | :---: |
| [![Выбор JDK, JRE и JavaFX](docs/images/catalog-ru.png)](docs/images/catalog-ru.png) | [![Обновления установленных версий](docs/images/updates-ru.png)](docs/images/updates-ru.png) | [![Какая Java будет первой в PATH](docs/images/environment-ru.png)](docs/images/environment-ru.png) |

Откройте снимок, чтобы рассмотреть детали.

- **Каталог** позволяет выбрать версию Java, JDK или JRE и поддержку JavaFX. Набор сборок зависит от поставщика. Перед установкой проверьте адрес архива, контрольную сумму и папку назначения.
- **Обновления** проверяют найденные установки по **Ctrl+5**, затем **F5**. Для внешней Java предлагается отдельная копия. Пакет менеджера можно заменить и при наличии резервной копии откатить.
- **Обновление менеджера** доступно на той же вкладке. Нажмите **Скачать обновление**. После проверки SHA-256 и аттестации GitHub нажмите **Обновить и перезапустить**. [Подробнее об откате](docs/UPDATES.md).
- **Корзина** хранит удалённые копии из менеджера. Откройте её через **Ctrl+8**. Клавиша **Enter** показывает план восстановления, а **Delete** открывает отдельное подтверждение безвозвратного удаления.

## Из PowerShell

Запустите команды из папки установленной или переносимой версии, где лежит `set-java.exe`. Последняя строка запускает первую Java из списка в отдельном процессе. Проверьте список и подставьте номер нужной строки вместо `#1`.

```powershell
.\set-java.exe list
.\set-java.exe doctor
.\set-java.exe run '#1' -- java -version
```

[Примеры команд](docs/ACTIVATION.md) · [Управление пакетами](docs/PACKAGES.md) · [Вопросы и ответы на английском](docs/guides/troubleshooting.md) · [Сборка из исходников](docs/RELEASE.md)

<details>
<summary><strong>Горячие клавиши и языки</strong></summary>

| Клавиши | Действие |
| --- | --- |
| Ctrl+1 · F5 | Вернуться в «Установки» и повторить поиск на диске |
| F2 · Ctrl+D | Изменить свойства или переключить отметку избранного |
| Shift+F10 | Открыть меню выбранной Java |
| Ctrl+I · Ctrl+Delete | Открыть план импорта или перемещения копии в корзину |
| Ctrl+6 · Ctrl+G | Открыть настройки и переключить язык |
| Ctrl+L · Ctrl+M | Сменить тему или настроить анимацию в «Настройках» |
| F1 · F3 | Открыть страницу «Об авторе» или отчёт об операции с хранилищем |

По умолчанию менеджер следует настройкам Windows. Доступны Русский, English, Deutsch, Español, Français, Português (Brasil) и 简体中文.

</details>

## Проект

[Как помочь проекту](CONTRIBUTING.md) · [Безопасность](SECURITY.md) · [Поддержать Articuno](DONATE.md) · [История изменений](CHANGELOG.md)

Java Version Manager - Copyright (C) 2026 Articuno

[Исходный код](https://github.com/PixelmonPRO/Java-Version-Manager) · [AGPL-3.0-only](LICENSE) с [дополнительными условиями раздела 7](ADDITIONAL-TERMS.txt) · [Товарные знаки](TRADEMARKS.md) · [Коммерческая лицензия](COMMERCIAL.md)

Менеджер поставляется без JDK и JRE. Права на них остаются у авторов и правообладателей. У каждой сборки своя лицензия. [Дистрибутивы Java](JAVA-DISTRIBUTIONS.txt) · [Уведомления](NOTICE) · [Лицензия PowerShell 1.x](LICENSES/CC-BY-NC-4.0.txt)

# Java Version Manager · PowerShell 1.x · Archive

[English](#english) · [Русский](#русский)

## English

The last PowerShell release is [v1.1.5](https://github.com/PixelmonPRO/Java-Version-Manager/releases/tag/v1.1.5). Its source is preserved in [archive/1.x](https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x). Development continues on 2.x in `main`. Existing scripts still read `main/version.json` to find this exact 1.x release.

1. Download [java-manager.zip](https://github.com/PixelmonPRO/Java-Version-Manager/releases/download/v1.1.5/java-manager.zip) and extract it completely. Keep the top-level `setup.bat` next to the `src` folder containing `set-java.ps1`. The recovery option in a standalone `setup.bat` depends on GitHub Latest and may fail once a different release is marked Latest.
2. Review `javaInstallPath` in `src/config.json`. Run the top-level `setup.bat` as administrator. It copies the scripts to `C:\Program Files\Java\scripts` by default and adds the directory to the system PATH.
3. Open a new Command Prompt. Check the launcher path before opening the menu, especially if you also have 2.x installed.

```bat
where.exe set-java
set-java.bat
```

The installer also creates `jav.bat` and `javas.bat`. At startup the manager checks for updates and may offer to clean the system PATH. Review changes before confirming. Use **2** to list available packages, **3** to install one, **1** to select an installed JDK and **Q** to exit. Check the result in a new terminal after a permanent change.

```bat
where.exe java
java -version
```

## Русский

Последняя версия для PowerShell — [v1.1.5](https://github.com/PixelmonPRO/Java-Version-Manager/releases/tag/v1.1.5). Её исходники сохранены в [archive/1.x](https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x). В `main` развивается 2.x. Старые сценарии читают `main/version.json`, который указывает на последнюю версию 1.x.

1. Скачайте [java-manager.zip](https://github.com/PixelmonPRO/Java-Version-Manager/releases/download/v1.1.5/java-manager.zip) и распакуйте его целиком. Убедитесь, что рядом с `setup.bat` есть папка `src` с файлом `set-java.ps1`. Восстановление файлов из отдельно скачанного `setup.bat` зависит от метки Latest и может перестать работать при смене основного выпуска.
2. Проверьте `javaInstallPath` в `src/config.json`. Запустите `setup.bat` из корня распакованной папки от имени администратора. Установщик копирует сценарии по умолчанию в `C:\Program Files\Java\scripts` и добавляет этот каталог в системный PATH.
3. Откройте новую командную строку. Перед открытием меню проверьте путь к программе, особенно если у вас есть и версия 2.x.

```bat
where.exe set-java
set-java.bat
```

Установщик также создаёт `jav.bat` и `javas.bat`. При запуске менеджер проверяет обновления и может предложить очистить системный PATH. Просмотрите изменения перед подтверждением. Выберите **2** для просмотра доступных пакетов, **3** для установки, **1** для выбора установленного JDK и **Q** для выхода. После постоянного переключения проверьте результат в новом терминале.

```bat
where.exe java
java -version
```

## License / Лицензия

© 2025–2026 PixelmonPRO, © 2025 Articuno · [Java Version Manager](https://github.com/PixelmonPRO/Java-Version-Manager)

The 1.x scripts and this revised guide are covered by [CC BY-NC 4.0](../../LICENSES/CC-BY-NC-4.0.txt).
Лицензия распространяется на сценарии 1.x и эту обновлённую инструкцию. При распространении укажите авторство и внесённые изменения. Коммерческое использование по этой лицензии запрещено.

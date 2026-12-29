# Java Version Manager · PowerShell 1.x

[English](#english) · [Русский](#русский)

## English

This edition uses Windows PowerShell 5.1 to manage JDKs and JREs on Windows.

1. Select a **v1.x.y** tag on the [releases page](https://github.com/PixelmonPRO/Java-Version-Manager/releases) and download `java-manager.zip`. Extract the whole archive. Check that `setup.bat` and the `src` folder containing `set-java.ps1` are next to each other.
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

Эта версия управляет JDK и JRE в Windows через Windows PowerShell 5.1.

1. На [странице выпусков](https://github.com/PixelmonPRO/Java-Version-Manager/releases) выберите тег **v1.x.y** и скачайте `java-manager.zip`. Распакуйте весь архив. Убедитесь, что рядом с `setup.bat` есть папка `src` с файлом `set-java.ps1`.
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

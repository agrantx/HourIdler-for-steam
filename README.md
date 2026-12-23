# HourIdler

Простое окно для накрутки часов в Steam: список игр, таймеры, поиск, автостоп.

Сборка (нужен .NET SDK на Windows): `dotnet build -c Release`
Результат: `bin/Release/net48/HourIdler.exe`. Перед запуском открой Steam.

Папка `SAM.API` взята из [SteamAchievementManager](https://github.com/gibbed/SteamAchievementManager) (gibbed)
и **изменена**: синтаксис переписан под старый компилятор, убраны лишние файлы. Лицензия в `SAM.API/LICENSE.txt`.

Накрутка часов противоречит духу правил Steam, используй на свой риск.

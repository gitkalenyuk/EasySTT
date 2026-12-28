## EasySTT 0.2.0 для Windows, macOS і Linux

Локальне голосове введення на базі [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). EasySTT розпізнає фразу на комп’ютері й вводить текст у вибране поле. [Сайт і демо](https://gitkalenyuk.github.io/EasySTT/) · [Інструкція](https://github.com/gitkalenyuk/EasySTT/blob/v0.2.0/README.md) · [English](https://github.com/gitkalenyuk/EasySTT/blob/v0.2.0/README.en.md) · [Русский](https://github.com/gitkalenyuk/EasySTT/blob/v0.2.0/README.ru.md)

| Система | Завантажити | Встановлення |
| --- | --- | --- |
| Windows 10 і 11 x64 | [EasySTT.exe](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.2.0/EasySTT.exe) | Запустіть EXE. Для оновлення вийдіть із попередньої версії через трей і замініть файл. |
| macOS 12+ · Apple Silicon та Intel | [Універсальний DMG](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.2.0/EasySTT-macOS-universal.dmg) | Перетягніть EasySTT у «Програми». Дозвольте мікрофон і, для введення тексту, доступ у розділі «Доступність». |
| Linux x86-64 · Ubuntu 22.04+ | [DEB](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.2.0/EasySTT-linux-amd64.deb) · [tar.gz](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.2.0/EasySTT-linux-x86_64.tar.gz) | У папці завантажень виконайте `sudo apt install ./EasySTT-linux-amd64.deb`. Для архіву потрібні ті ж системні бібліотеки. |

**Перший запуск**

Виберіть мови й мікрофон. Стандартні моделі для української, англійської й російської разом із допоміжними файлами займають 39,9 МБ. Після завантаження можна диктувати офлайн. Поставте курсор у поле, затисніть **Ctrl + Shift + Пробіл**, скажіть фразу й відпустіть. Копіювання та історію вимкнено за замовчуванням.

**Особливості першого випуску для Mac і Linux**

- Збірки створені в GitHub Actions. На Mac перевірено архітектури arm64 і x86_64. У Linux протестовано X11 з віртуальним мікрофоном і полем GTK.
- Windows EXE без підпису видавця. На Mac підпис локальний, без Developer ID і нотаризації. macOS може заблокувати запуск. Перевірте [контрольні суми SHA-256](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.2.0/SHA256SUMS.txt) і [поради Apple](https://support.apple.com/uk-ua/102445).
- На Linux рекомендовано X11. Під Wayland потрібні портал Global Shortcuts та підтримка AT-SPI в редакторі. Альтернативи — системна комбінація для `easystt --toggle` та режим «Лише копіювати». За відсутності трея згорніть вікно.
- Будь ласка, [пишіть про проблеми](https://github.com/gitkalenyuk/EasySTT/issues) із конкретним мікрофоном або редактором. Вкажіть систему, програму для введення та мову диктування. Не додавайте приватні записи чи тексти.

Код застосунку відкритий за [GPL-3.0-or-later](https://github.com/gitkalenyuk/EasySTT/blob/v0.2.0/LICENSE). Моделі завантажуються окремо з Hugging Face.

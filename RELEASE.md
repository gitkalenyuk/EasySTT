## EasySTT 0.3.0 · Введення під час диктування

Локальне голосове введення на базі [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). EasySTT розпізнає фразу на комп’ютері й вводить текст у вибране поле. [Сайт і демо](https://gitkalenyuk.github.io/EasySTT/) · [Інструкція](https://github.com/gitkalenyuk/EasySTT/blob/v0.3.0/README.md) · [English](https://github.com/gitkalenyuk/EasySTT/blob/v0.3.0/README.en.md) · [Русский](https://github.com/gitkalenyuk/EasySTT/blob/v0.3.0/README.ru.md)

| Система | Завантажити | Встановлення |
| --- | --- | --- |
| Windows 10 і 11 x64 | [EasySTT.exe](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.3.0/EasySTT.exe) | Запустіть EXE. Для оновлення вийдіть із попередньої версії через трей і замініть файл. |
| macOS 12+ · Apple Silicon та Intel | [Універсальний DMG](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.3.0/EasySTT-macOS-universal.dmg) | Перетягніть EasySTT у «Програми». Дозвольте мікрофон і, для введення тексту, доступ у розділі «Доступність». |
| Linux x86-64 · Ubuntu 22.04+ | [DEB](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.3.0/EasySTT-linux-amd64.deb) · [tar.gz](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.3.0/EasySTT-linux-x86_64.tar.gz) | У папці завантажень виконайте `sudo apt install ./EasySTT-linux-amd64.deb`. Для архіву потрібні ті ж системні бібліотеки. |

**Перший запуск**

Виберіть мови й мікрофон. Стандартні моделі для української, англійської й російської разом із допоміжними файлами займають 39,9 МБ. Після завантаження можна диктувати офлайн. Поставте курсор у поле, затисніть **Ctrl + Shift + Пробіл**, скажіть фразу й відпустіть. Копіювання та історію вимкнено за замовчуванням.

**Як бачити слова під час запису**

Відкрийте **Запис і текст** та ввімкніть **Вводити під час диктування**. Виберіть **Вставляти текст** або **Вставляти й копіювати**. Слова з’являються в активному полі короткими фрагментами. Режим працює з утриманням клавіш і двома натисканнями. [Порівняйте обидва варіанти введення в демо](https://gitkalenyuk.github.io/EasySTT/#demo).

Для швидшого початку можна вибрати мову вручну. Уведені слова залишаються на місці, навіть якщо натиснути **Esc**. До буфера й історії потрапляє тільки завершений текст за вашими налаштуваннями. Для уточнення всієї фрази й поділу на абзаци залиште перемикач вимкненим. Цей режим діє за замовчуванням.

**Сумісність**

- У Windows перевірено введення в стандартне текстове поле та в Chrome із затиснутими клавішами. У Linux перевірено X11 з віртуальним мікрофоном і полем GTK. Для Mac перевірено універсальний пакет arm64 і x86_64.
- Windows EXE без підпису видавця. На Mac підпис локальний, без Developer ID і нотаризації. macOS може заблокувати запуск. Перевірте [контрольні суми SHA-256](https://github.com/gitkalenyuk/EasySTT/releases/download/v0.3.0/SHA256SUMS.txt) і [поради Apple](https://support.apple.com/uk-ua/102445).
- Деякі редактори ігнорують введення з утриманням клавіш. У такому разі спробуйте **Два натискання**. У Linux під X11 без AT-SPI введення відбудеться після відпускання клавіш. У Wayland потрібні портал Global Shortcuts та підтримка AT-SPI в редакторі.
- Будь ласка, [пишіть про проблеми](https://github.com/gitkalenyuk/EasySTT/issues) із конкретним мікрофоном або редактором. Вкажіть систему, програму для введення та мову диктування. Не додавайте приватні записи чи тексти.

Код застосунку відкритий за [GPL-3.0-or-later](https://github.com/gitkalenyuk/EasySTT/blob/v0.3.0/LICENSE). Моделі завантажуються окремо з Hugging Face.

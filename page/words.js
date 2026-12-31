// Everything the page says, in both languages. tests/page.rs checks that neither lacks a line.
const WORDS = {
  en: {
    tabs: ["Owl", "Computer", "Drawing"], hint: "Click me", saved: "Changes work at once",
    meet: "Nice to meet you!", meet_note: "Install puts me in your Start menu, for you alone. Or I just run from this file, and nothing changes on your PC.", install: "Install", just_run: "Just run it", failed: "That didn't work. Maybe an older owl is still in the way? I run fine from here too.", offer: "Install on this PC",
    colour: "Colour", colours: ["Midnight", "Tawny", "Snowy"], size: "Size",
    yarn: "Ball of yarn", yarn_note: "Something to push around your desktop.", lights: "String of lights", lights_note: "It's the holidays: the yarn has turned into lights. Mind the owl.",
    hide: "Hide the arrow", hide_note: "The owl is the pointer. An orange dot marks the spot.", holidays: "Holidays", holidays_note: "Hats and snow in winter, and a party at New Year.",
    auto: "Start with Windows", auto_note: "The owl is there when you sign in.", language: "Language", languages: ["Like Windows", "English", "Русский"],
    keys: "Shortcuts", key_names: ["Pause or wake", "Do a trick"], no_key: "None", press: "Press the keys…", clear: "Clear", keys_note: "They work everywhere, even when the owl is asleep.", keys_taken: "Another program already uses that. Try a different one.",
    check: "Look for updates", check_note: "Asks GitHub once a day. Nothing is installed without your click.", check_now: "Check now",
    fast: "High performance", fast_note: "A picture for every refresh of the screen. Smoother, and more work for the processor.", smooth: "Smooth at rest and asleep", smooth_note: "The full frame rate even when the owl stands still or sleeps.",
    card: "Draw with the graphics card", trial: "Trial", card_note: "Takes the work off the processor.", now: "Right now",
  },
  ru: {
    tabs: ["Сова", "Компьютер", "Рисование"], hint: "Щёлкни меня", saved: "Всё меняется сразу",
    meet: "Приятно познакомиться!", meet_note: "Можно установить меня: я появлюсь в меню «Пуск», только у вас. Или просто запускайте этот файл, и на компьютере ничего не изменится.", install: "Установить", just_run: "Просто запустить", failed: "Не получилось. Может, мешает старая сова? Я и отсюда отлично работаю.", offer: "Установить на компьютер",
    colour: "Окрас", colours: ["Полуночная", "Бурая", "Полярная"], size: "Размер",
    yarn: "Клубок ниток", yarn_note: "Его можно катать по рабочему столу.", lights: "Гирлянда", lights_note: "Праздники: клубок превратился в гирлянду. Берегите сову.",
    hide: "Спрятать стрелку", hide_note: "Сова вместо курсора. Точку щелчка отмечает оранжевое пятнышко.", holidays: "Праздники", holidays_note: "Зимой шапка и снег, а в Новый год вечеринка.",
    auto: "Запускать вместе с Windows", auto_note: "Сова прилетает, когда вы входите в систему.", language: "Язык", languages: ["Как в Windows", "English", "Русский"],
    keys: "Сочетания клавиш", key_names: ["Пауза", "Показать трюк"], no_key: "Нет", press: "Нажмите клавиши…", clear: "Убрать", keys_note: "Работают везде, даже когда сова спит.", keys_taken: "Это сочетание уже занято другой программой. Попробуйте другое.",
    check: "Проверять обновления", check_note: "Раз в день спрашивает GitHub. Без вашего щелчка ничего не ставится.", check_now: "Проверить",
    fast: "Высокая производительность", fast_note: "Новый кадр на каждое обновление экрана. Плавнее, но сильнее нагружает процессор.", smooth: "Плавно в покое и во сне", smooth_note: "Полная частота кадров, даже когда сова стоит или спит.",
    card: "Рисовать на видеокарте", trial: "Проба", card_note: "Снимает работу с процессора.", now: "Сейчас",
  },
};

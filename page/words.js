// Everything the page says, in both languages. tests/page.rs checks that neither lacks a line.
const WORDS = {
  en: {
    tabs: ["Owl", "Computer", "Performance"], hint: "Click me",
    meet: "Nice to meet you!", meet_note: "Install me and you'll find me in the Start menu. Or just run this file whenever you want me around.", install: "Install", just_run: "Just run it", failed: "That didn't work. You can still just run me.", offer: "Install on this PC",
    colour: "Colour", colours: ["Midnight", "Tawny", "Snowy"], size: "Size",
    yarn: "Ball of yarn", yarn_note: "Something to push around your desktop.", lights: "String of lights", lights_note: "Yarn, but for the holidays. The owl gets tangled in it.",
    hide: "Hide the arrow", hide_note: "The owl becomes the pointer. An orange dot shows where you click.", holidays: "Holidays", holidays_note: "Hats and snow in winter, and a party at New Year.",
    auto: "Start with Windows", language: "Language", languages: ["Like Windows", "English", "Русский"],
    keys: "Shortcuts", key_names: ["Pause or wake", "Do a trick"], no_key: "None", press: "Press the keys…", clear: "Clear", keys_taken: "Another program already uses that. Try a different one.",
    check: "Look for updates", check_note: "Once a day. Nothing is installed until you say so.", check_now: "Check now",
    fast: "High performance", fast_note: "Smoother on fast screens, but uses more of the processor.", smooth: "Smooth at rest and asleep", smooth_note: "The owl stays smooth when it stands still or sleeps. Uses more of the processor then.",
    card: "Draw with the graphics card", card_note: "Less work for the processor. It's new, so switch it off if the owl looks wrong.", now: "Right now",
  },
  ru: {
    tabs: ["Сова", "Компьютер", "Скорость"], hint: "Щёлкни меня",
    meet: "Приятно познакомиться!", meet_note: "Установите меня, и я буду в меню «Пуск». Или просто запускайте этот файл, когда захотите меня видеть.", install: "Установить", just_run: "Просто запустить", failed: "Не получилось. Но меня можно просто запускать.", offer: "Установить на компьютер",
    colour: "Окрас", colours: ["Полуночная", "Бурая", "Полярная"], size: "Размер",
    yarn: "Клубок ниток", yarn_note: "Его можно катать по рабочему столу.", lights: "Гирлянда", lights_note: "Тот же клубок, но праздничный. Сова в нём запутывается.",
    hide: "Спрятать стрелку", hide_note: "Сова становится курсором. Куда вы щёлкаете, показывает оранжевая точка.", holidays: "Праздники", holidays_note: "Зимой шапка и снег, а в Новый год вечеринка.",
    auto: "Запускать вместе с Windows", language: "Язык", languages: ["Как в Windows", "English", "Русский"],
    keys: "Сочетания клавиш", key_names: ["Пауза", "Показать трюк"], no_key: "Нет", press: "Нажмите клавиши…", clear: "Убрать", keys_taken: "Это сочетание уже занято другой программой. Попробуйте другое.",
    check: "Проверять обновления", check_note: "Раз в день. Без вашего согласия ничего не ставится.", check_now: "Проверить",
    fast: "Высокая производительность", fast_note: "Плавнее на быстрых экранах, но сильнее нагружает процессор.", smooth: "Плавно в покое и во сне", smooth_note: "Сова движется плавно, даже когда стоит или спит, но сильнее нагружает процессор.",
    card: "Рисовать на видеокарте", card_note: "Меньше работы для процессора. Это новинка: если сова выглядит странно, выключите.", now: "Сейчас",
  },
};

//! Everything the program says, in English and Russian.
use owl::Trick;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang { En, Ru }
/// What can be picked in the menu: its name in settings.txt, and the language (None follows Windows).
pub const CHOICES: [(&str, Option<Lang>); 3] = [("auto", None), ("en", Some(Lang::En)), ("ru", Some(Lang::Ru))];
pub fn resolve(choice: usize) -> Lang {
    CHOICES[choice].1.unwrap_or_else(|| if unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x19 { Lang::Ru } else { Lang::En })
}

pub struct Words {
    pub paused: &'static str,
    pub pause: &'static str, pub colour: &'static str, pub size: &'static str, pub trick: &'static str, pub yarn: &'static str,
    pub hide_arrow: &'static str, pub autostart: &'static str, pub language: &'static str, pub automatic: &'static str, pub quit: &'static str,
    pub themes: [&'static str; 3], pub sizes: [&'static str; 4],
    pub settings: &'static str, pub fast: &'static str, pub fast_note: &'static str, pub smooth: &'static str, pub smooth_note: &'static str, pub close: &'static str,
    pub card: &'static str, pub no_card: &'static str, pub lost_card: &'static str, pub processor: &'static str, pub of_core: &'static str, pub of_card: &'static str, pub fps: &'static str, pub mb: &'static str,
    pub check: &'static str, pub check_now: &'static str, pub answers: [&'static str; 3], pub check_note: &'static str, pub is_here: fn(&str) -> String, pub update: &'static str, pub updating: &'static str, pub update_failed: &'static str, pub update_to: fn(&str, bool) -> String,
    pub keys: &'static str, pub key_names: [&'static str; 2], pub keys_note: &'static str, pub keys_taken: &'static str,
    #[cfg(feature = "try-out")] pub again: &'static str,
    pub home: &'static str, pub home_hot: &'static str, pub install: &'static str, pub leave: &'static str, pub leave_note: &'static str, pub leave_settings: &'static str, pub leave_yes: &'static str, pub leave_no: &'static str,
    pub holidays: &'static str, pub holidays_note: &'static str,
}
const EN: Words = Words {
    paused: "paused",
    pause: "Pause", colour: "Colour", size: "Size", trick: "Do a trick", yarn: "Ball of yarn",
    hide_arrow: "Hide the arrow (the owl is the pointer)", autostart: "Start with Windows", language: "Language / Язык", automatic: "Automatic", quit: "Quit",
    themes: ["Midnight", "Tawny", "Snowy"], sizes: ["Small", "Medium", "Large", "Huge"],
    settings: "Settings…", fast: "High performance", fast_note: "Smoother on fast screens, but uses more of the processor.", smooth: "Full frame rate at rest and asleep", smooth_note: "The owl stays smooth when it stands still or sleeps, but uses more of the processor then.", close: "Close",
    card: "Draw with the graphics card (trial)", no_card: "No usable graphics card. ", lost_card: "The graphics card failed. ", processor: "Processor", of_core: "of one core", of_card: "of the card", fps: "fps", mb: "MB",
    check: "Check for updates", check_now: "Check now", answers: ["Asking GitHub…", "You have the newest version.", "No answer from GitHub. Try again later."], check_note: "Asks GitHub once a day. Installs only on your click.", is_here: |v| format!("{v} is here!"), update: "Update", updating: "Updating…", update_failed: "That didn't work",
    update_to: |v, failed| if failed { format!("Update to {v} (didn't work, try again)") } else { format!("Update to {v}") },
    keys: "Shortcuts", key_names: ["Pause or wake", "Do a trick"], keys_note: "Click a box and press the keys. Backspace clears it.", keys_taken: "That shortcut is already in use. Try a different one.",
    #[cfg(feature = "try-out")] again: "Show the introduction again",
    home: "I live here!", home_hot: "Settings", install: "Install…", leave: "Remove the owl from this PC?", leave_note: "The program, its place in the Start menu and starting with Windows all go. You can bring it back at any time.", leave_settings: "Forget my settings too", leave_yes: "Remove", leave_no: "Keep it",
    holidays: "Holidays", holidays_note: "A hat in winter, and a party at New Year.",
};
const RU: Words = Words {
    paused: "на паузе",
    pause: "Пауза", colour: "Окрас", size: "Размер", trick: "Показать трюк", yarn: "Клубок ниток",
    hide_arrow: "Спрятать стрелку (сова вместо курсора)", autostart: "Запускать вместе с Windows", language: "Язык / Language", automatic: "Как в Windows", quit: "Выход",
    themes: ["Полуночная", "Бурая", "Полярная"], sizes: ["Маленькая", "Средняя", "Большая", "Огромная"],
    settings: "Настройки…", fast: "Высокая производительность", fast_note: "Плавнее на быстрых экранах, но сильнее нагружает процессор.", smooth: "Полная частота кадров в покое и во сне", smooth_note: "Сова движется плавно, даже когда стоит или спит, но сильнее нагружает процессор.", close: "Закрыть",
    card: "Рисовать на видеокарте (проба)", no_card: "Подходящей видеокарты нет. ", lost_card: "Видеокарта дала сбой. ", processor: "Процессор", of_core: "одного ядра", of_card: "видеокарты", fps: "к/с", mb: "МБ",
    check: "Проверять обновления", check_now: "Проверить", answers: ["Спрашиваю GitHub…", "У вас последняя версия.", "GitHub не отвечает. Попробуйте позже."], check_note: "Раз в день на GitHub. Ставит только по клику.", is_here: |v| format!("Вышла {v}!"), update: "Обновить", updating: "Обновляю…", update_failed: "Не получилось",
    update_to: |v, failed| if failed { format!("Обновить до {v} (не вышло, попробовать ещё)") } else { format!("Обновить до {v}") },
    keys: "Сочетания клавиш", key_names: ["Пауза", "Показать трюк"], keys_note: "Щёлкните поле и нажмите клавиши. Backspace очищает.", keys_taken: "Это сочетание уже занято. Попробуйте другое.",
    #[cfg(feature = "try-out")] again: "Показать знакомство ещё раз",
    home: "Я живу здесь!", home_hot: "Настройки", install: "Установить…", leave: "Удалить сову с этого компьютера?", leave_note: "Исчезнут программа, её значок в меню «Пуск» и запуск вместе с Windows. Вернуть сову можно в любой момент.", leave_settings: "Забыть и мои настройки", leave_yes: "Удалить", leave_no: "Оставить",
    holidays: "Праздники", holidays_note: "Зимой шапка, а в Новый год вечеринка.",
};
impl Lang {
    pub fn words(self) -> &'static Words { match self { Lang::En => &EN, Lang::Ru => &RU } }
    pub fn trick(self, t: Trick, english: &'static str) -> &'static str {
        if self == Lang::En { return english; }
        match t {
            Trick::Hoot => "Ухнуть", Trick::TiltL | Trick::TiltR => "Наклонить голову", Trick::LookBehind => "Оглянуться", Trick::Stretch => "Размять крыло",
            Trick::Preen => "Почистить перья", Trick::Flap => "Похлопать крыльями", Trick::Tumble => "Кувыркнуться", Trick::Pounce => "Прыгнуть на добычу",
            Trick::Dizzy => "Голова кругом", Trick::Petted => "Погладить", Trick::Moult => "Уронить перо", Trick::Pellet => "Отрыгнуть погадку",
            Trick::Yawn => "Зевнуть", Trick::Nap => "Вздремнуть", Trick::Ruffle => "Встряхнуться",
            Trick::TapLeft | Trick::TapRight => english,
        }
    }
}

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
    pub keys: &'static str, pub key_names: [&'static str; 4], pub keys_note: &'static str, pub keys_taken: &'static str,
    pub home: &'static str, pub home_hot: &'static str, pub install: &'static str, pub leave: &'static str, pub leave_settings: &'static str, pub leave_yes: &'static str, pub leave_no: &'static str,
    pub distance: &'static str, pub side: &'static str, pub on_arrow: &'static str, pub any_side: &'static str, pub sides: [&'static str; 8],
    pub free: &'static str, pub come_here: &'static str, pub let_go: &'static str, pub to_bed: &'static str, pub wake_up: &'static str,
    pub mischief: &'static str, pub levels: [&'static str; 3], pub notepad: &'static str,
    pub holidays: &'static str,
}
const EN: Words = Words {
    paused: "paused",
    pause: "Pause", colour: "Colour", size: "Size", trick: "Do a trick", yarn: "Ball of yarn",
    hide_arrow: "Hide the arrow (the owl is the pointer)", autostart: "Start with Windows", language: "Language / Язык", automatic: "Automatic", quit: "Quit",
    themes: ["Midnight", "Tawny", "Snowy"], sizes: ["Small", "Medium", "Large", "Huge"],
    settings: "Settings…", fast: "High performance", fast_note: "Smoother on fast screens, but uses more of the processor.", smooth: "Full frame rate at rest and asleep", smooth_note: "The owl stays smooth when it stands still or sleeps, but uses more of the processor then.", close: "Close",
    card: "Draw with the graphics card", no_card: "No usable graphics card. ", lost_card: "The graphics card failed. ", processor: "Processor", of_core: "of one core", of_card: "of the card", fps: "fps", mb: "MB",
    check: "Check for updates", check_now: "Check now", answers: ["Looking…", "You have the newest version.", "Couldn't check right now. Try again later."], check_note: "Once a day. Installs only when you say so.", is_here: |v| format!("{v} is here!"), update: "Update", updating: "Updating…", update_failed: "That didn't work",
    update_to: |v, failed| if failed { format!("Update to {v} (didn't work, try again)") } else { format!("Update to {v}") },
    keys: "Shortcuts", key_names: ["Pause or wake", "Do a trick", "Call the free owl", "Send it to bed"], keys_note: "Click a box and press the keys. Backspace clears it.", keys_taken: "That shortcut is already in use. Try a different one.",
    home: "I live here!", home_hot: "Settings", install: "Install", leave: "Remove the owl from this PC?", leave_settings: "Delete my settings too", leave_yes: "Remove", leave_no: "Keep it",
    distance: "Distance from arrow", side: "Side", on_arrow: "On the arrow", any_side: "Any side", sides: ["Above", "Upper right", "Right", "Lower right", "Below", "Lower left", "Left", "Upper left"],
    free: "Free owl (it lives on the desktop)", come_here: "Come here", let_go: "Off you go", to_bed: "Go to bed", wake_up: "Wake up",
    mischief: "Mischief", levels: ["Good owl", "Cheeky", "Absolute menace"], notepad: "Hootpad",
    holidays: "Holidays",
};
const RU: Words = Words {
    paused: "на паузе",
    pause: "Пауза", colour: "Окрас", size: "Размер", trick: "Показать трюк", yarn: "Клубок ниток",
    hide_arrow: "Спрятать стрелку (сова вместо курсора)", autostart: "Запускать вместе с Windows", language: "Язык / Language", automatic: "Как в Windows", quit: "Выход",
    themes: ["Полуночная", "Бурая", "Полярная"], sizes: ["Маленькая", "Средняя", "Большая", "Огромная"],
    settings: "Настройки…", fast: "Высокая производительность", fast_note: "Плавнее на быстрых экранах, но сильнее нагружает процессор.", smooth: "Полная частота кадров в покое и во сне", smooth_note: "Сова движется плавно, даже когда стоит или спит, но сильнее нагружает процессор.", close: "Закрыть",
    card: "Рисовать на видеокарте", no_card: "Подходящей видеокарты нет. ", lost_card: "Видеокарта дала сбой. ", processor: "Процессор", of_core: "одного ядра", of_card: "видеокарты", fps: "к/с", mb: "МБ",
    check: "Проверять обновления", check_now: "Проверить", answers: ["Проверяю…", "У вас последняя версия.", "Сейчас не получилось. Попробуйте позже."], check_note: "Раз в день. Без вашего согласия не ставит.", is_here: |v| format!("Вышла {v}!"), update: "Обновить", updating: "Обновляю…", update_failed: "Не получилось",
    update_to: |v, failed| if failed { format!("Обновить до {v} (не вышло, попробовать ещё)") } else { format!("Обновить до {v}") },
    keys: "Сочетания клавиш", key_names: ["Пауза", "Показать трюк", "Позвать сову", "Отправить спать"], keys_note: "Щёлкните поле и нажмите клавиши. Backspace очищает.", keys_taken: "Это сочетание уже занято. Попробуйте другое.",
    home: "Я живу здесь!", home_hot: "Настройки", install: "Установить", leave: "Удалить сову с этого компьютера?", leave_settings: "Удалить и мои настройки", leave_yes: "Удалить", leave_no: "Оставить",
    distance: "До стрелки", side: "Сторона", on_arrow: "На стрелке", any_side: "Любая", sides: ["Сверху", "Справа сверху", "Справа", "Справа снизу", "Снизу", "Слева снизу", "Слева", "Слева сверху"],
    free: "Вольная сова (живёт на рабочем столе)", come_here: "Лети сюда", let_go: "Лети гуляй", to_bed: "Иди спать", wake_up: "Просыпайся",
    mischief: "Озорство", levels: ["Паинька", "Хулиганка", "Бандитка"], notepad: "Совиный блокнот",
    holidays: "Праздники",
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

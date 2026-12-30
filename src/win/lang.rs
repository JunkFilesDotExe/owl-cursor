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
    pub hello: &'static str, pub paused_tip: &'static str,
    pub pause: &'static str, pub colour: &'static str, pub size: &'static str, pub trick: &'static str, pub yarn: &'static str,
    pub hide_arrow: &'static str, pub autostart: &'static str, pub language: &'static str, pub automatic: &'static str, pub quit: &'static str,
    pub themes: [&'static str; 3], pub sizes: [&'static str; 4],
}
const EN: Words = Words {
    hello: "Your owl has landed. Right-click its icon down here for colours, sizes, tricks and Quit.", paused_tip: "Owl Cursor (paused)",
    pause: "Pause", colour: "Colour", size: "Size", trick: "Do a trick", yarn: "Ball of yarn",
    hide_arrow: "Hide the arrow (the owl is the pointer)", autostart: "Start with Windows", language: "Language / Язык", automatic: "Automatic", quit: "Quit",
    themes: ["Midnight", "Tawny", "Snowy"], sizes: ["Small", "Medium", "Large", "Huge"],
};
const RU: Words = Words {
    hello: "Сова прилетела! Щёлкните правой кнопкой по её значку: там окрас, размер, трюки и выход.", paused_tip: "Owl Cursor (на паузе)",
    pause: "Пауза", colour: "Окрас", size: "Размер", trick: "Показать трюк", yarn: "Клубок ниток",
    hide_arrow: "Спрятать стрелку (сова вместо курсора)", autostart: "Запускать вместе с Windows", language: "Язык / Language", automatic: "Как в Windows", quit: "Выход",
    themes: ["Полуночная", "Бурая", "Полярная"], sizes: ["Маленькая", "Средняя", "Большая", "Огромная"],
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

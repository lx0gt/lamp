//! What kind of night a song makes of the rave: who's on the stage, where it is, and how people dance to it.

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Hash)]
pub enum Night {
    #[default]
    Rave,
    Band,
    Rap,
    Gulf,
    Disco,
    Pop,
    Yard,
}
impl Night {
    pub const ALL: [Night; 7] = [Night::Rave, Night::Band, Night::Rap, Night::Gulf, Night::Disco, Night::Pop, Night::Yard];
    /// What it's called, for people and in the settings.
    pub fn name(self) -> &'static str {
        match self {
            Night::Rave => "rave",
            Night::Band => "rock",
            Night::Rap => "rap",
            Night::Gulf => "gulf",
            Night::Disco => "disco",
            Night::Pop => "pop group",
            Night::Yard => "hardbass",
        }
    }
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|n| n.name() == s)
    }
}
/// How much it sounds like loud guitars (see mood.rs), and like rap with these words: None when lamp doesn't know yet.
#[derive(Clone, Copy, Default, Debug)]
pub struct Ear {
    pub rock: Option<f32>,
    pub rap: Option<f32>,
    /// the whole song is slow and tender
    pub slow: bool,
    pub bpm: f32,
}

/// Singers from the Gulf, for when a shop only says "Arabic". Written the way shops write them, and in Arabic.
const GULF: &str = "hussain al jassmi|حسين الجسمي|ahlam|أحلام|احلام|balqees|بلقيس|eida al menhali|عيضة المنهالي|عيضه المنهالي|mehad hamad|ميحد حمد|hamad al ameri|hamad alameri|حمد العامري|fayez al saeed|فايز السعيد|shamma hamdan|شمة حمدان|mohammed al shehhi|محمد الشحي|faisal al jasim|فيصل الجاسم|abdullah belkhair|عبدالله بالخير|عبد الله بلخير|al wasmi|الوسمي|harbi al amri|حربي العامري|khalid mohammed|saif al fares|علي بن محمد|ali bin mohammed|diana haddad|ديانا حداد|alwasmy|mohammed abdu|mohamed abdo|محمد عبده|talal maddah|طلال مداح|abdul majeed abdullah|abdulmajeed abdullah|عبدالمجيد عبدالله|عبد المجيد عبد الله|rashed al majed|rashed almajid|rashid al majid|راشد الماجد|rabeh saqer|رابح صقر|khalid abdulrahman|خالد عبدالرحمن|خالد عبد الرحمن|abdallah al rowaished|abdullah al rowaished|عبدالله الرويشد|عبد الله الرويشد|nawal el kuwaitia|nawal al kuwaitia|نوال الكويتية|نوال الكويتيه|nabil shuail|nabeel shuail|نبيل شعيل|ayed|عايض|majid al mohandis|ماجد المهندس|aseel hameem|أصيل هميم|اصيل هميم|aseel abu bakr|أصيل أبو بكر|waed|وعد|dalia mubarak|داليا مبارك|zena emad|زينة عماد|ismail mubarak|إسماعيل مبارك|اسماعيل مبارك|abadi al johar|عبادي الجوهر|humood alkhudher|حمود الخضر|bader al shuaibi|بدر الشعيبي|mutref al mutref|مطرف المطرف|fahad al kubaisi|فهد الكبيسي|essa al marzouq|عيسى المرزوق|sultan khalifa|سلطان خليفة|fahad bin fasla|فهد بن فصلا|shabel al dawasri|شبل الدواسري|ghareeb al mukhles|غريب آل مخلص|miami band|فرقة ميامي|abdulaziz louis|عبدالعزيز لويس|abdul aziz al mansour|mohammed al salem|abdullah al farwan|jaber al kaser|جابر الكاسر|badr al shuaibi|ali saber|علي صابر|adel ebrahim|عادل إبراهيم|jassim mohammed|hala al turk|حلا الترك|umar al baz|مساعد البلوشي|musaed al balushi|ibrahim al hakami|إبراهيم الحكمي|zayed al saleh|زايد الصالح|ahmed al harmi|أحمد الهرمي|khalid al mulla|abdullah al manea";
const HARD: &str = "hard bass school|xs project|dj blyatman|gopnik mcblyat|tri poloski|3 полоски|три полоски|alan aztec|russian village boys|uamee|slav king|hbkn|russkaja hardbass|hardbass|hard bass|хардбас|хард басс|хард-басс|sadsvit hard|dj snat|пампинг|pumping house|cheeki breeki|чики брики|xs-project|bass zilla|gopnik";

fn has(s: &str, list: &str) -> bool {
    list.split('|').any(|w| {
        let n = w.chars().count();
        if n <= 6 { s.split(|c: char| !c.is_alphanumeric()).any(|p| p == w) } else { s.contains(w) }
    })
}
fn script(s: &str, from: char, to: char) -> bool {
    s.chars().filter(|c| (from..=to).contains(c)).count() >= 2
}

/// `who`: its artists, `title`: its name, `kind`: what a shop files it under. `was`: the night it is now: with nothing
/// known yet, or right between two, it stays.
pub fn night(ear: Ear, who: &str, title: &str, kind: Option<&str>, was: Night) -> Night {
    let k = kind.unwrap_or_default().to_lowercase();
    let any = |l: &[&str]| l.iter().any(|w| k.contains(w));
    let (who, title) = (who.to_lowercase(), title.to_lowercase());
    let all = format!("{who} {title}");
    if has(&all, HARD) || (script(&all, 'а', 'я') && any(&["dance", "electronic", "hardcore", "techno", "house"]) && ear.bpm > 142.) {
        return Night::Yard;
    }
    let arabic = script(&all, '\u{0621}', '\u{064a}') || any(&["arab", "worldwide", "middle east"]);
    if any(&["khaleeji", "khaliji", "gulf", "shailat", "jalsat", "emirati", "saudi", "kuwait"]) || has(&who, GULF) && (arabic || k.is_empty() || any(&["pop", "folk", "world"])) {
        return Night::Gulf;
    }
    if any(&["k-pop", "korean", "j-pop", "boy band", "girl group"]) || script(&all, '\u{ac00}', '\u{d7a3}') {
        return Night::Pop;
    }
    if any(&["disco", "funk", "boogie", "motown"]) {
        return Night::Disco;
    }
    // sad rap stays where the lighters are
    if any(&["hip-hop", "hip hop", "rap", "trap", "drill", "grime"]) {
        return if ear.slow { Night::Rave } else { Night::Rap };
    }
    if ear.rock.is_none() && kind.is_none() {
        return was; // nothing is known: the band doesn't leave between two of theirs
    }
    if rocks(ear.rock.map(|s| s + if was == Night::Band { 0.5 } else { -0.2 }), kind) {
        return Night::Band;
    }
    if !ear.slow && ear.rap.is_some_and(|r| r > if k.is_empty() { 1.2 } else if any(&["r&b", "soul"]) { 1.6 } else { 9. } - if was == Night::Rap { 0.6 } else { 0. }) {
        return Night::Rap;
    }
    Night::Rave
}
/// `sound`: how much it sounds like loud guitars, `kind`: what a shop calls it.
fn rocks(sound: Option<f32>, kind: Option<&str>) -> bool {
    let k = kind.unwrap_or_default().to_lowercase();
    let any = |l: &[&str]| l.iter().any(|w| k.contains(w));
    let filed = if any(&["metal", "hard rock", "punk", "grunge", "hardcore", "rock & roll", "metalcore"]) {
        4.5
    } else if any(&["soft rock", "country", "christian"]) {
        -1.5
    } else if any(&["rock"]) {
        1.6
    } else if any(&["alternative", "indie"]) {
        -0.2
    } else if k.is_empty() {
        // nobody says: then it has to be very clear
        -1.9
    } else {
        -4.5
    };
    sound.unwrap_or(-0.5) + filed > 0.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_song_gets_its_night() {
        let e = |rock: f32, rap: f32, slow: bool| Ear { rock: Some(rock), rap: Some(rap), slow, bpm: 120. };
        let n = |ear, who, title, kind| night(ear, who, title, kind, Night::Rave);
        assert_eq!(n(e(3., -2., false), "Slipknot", "Duality", Some("Metal")), Night::Band);
        assert_eq!(n(e(-3., 3., false), "Travis Scott", "FE!N", Some("Hip-Hop/Rap")), Night::Rap);
        assert_eq!(n(e(-1., 2., true), "Lil Peep", "Star Shopping", Some("Hip-Hop/Rap")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Hussain Al Jassmi", "Boshret Kheir", Some("Arabic")), Night::Gulf);
        assert_eq!(n(e(-3., 0., false), "عيضة المنهالي", "متصوع", None), Night::Gulf);
        assert_eq!(n(e(-3., 0., false), "Amr Diab", "Nour El Ein", Some("Arabic")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Anyone", "Song", Some("Khaleeji")), Night::Gulf);
        assert_eq!(n(e(-3., 0., false), "Hard Bass School", "Narkotik Kal", Some("Dance")), Night::Yard);
        assert_eq!(n(Ear { bpm: 150., ..e(-3., 0., false) }, "Кто-то", "Песня", Some("Dance")), Night::Yard);
        assert_eq!(n(e(-3., 0., false), "BLACKPINK", "뚜두뚜두", Some("K-Pop")), Night::Pop);
        assert_eq!(n(e(-3., 0., false), "Chic", "Good Times", Some("Disco")), Night::Disco);
        assert_eq!(n(e(-3., 0., false), "Boris Brejcha", "Gravity", Some("Dance")), Night::Rave);
        assert_eq!(n(e(-3., -1., false), "Zedd", "Clarity", Some("Dance")), Night::Rave);
        assert_eq!(night(Ear::default(), "x", "y", None, Night::Band), Night::Band);
        // the numbers a shop and an ear agree on
        assert!(rocks(None, Some("Metal")) && rocks(Some(-2.), Some("Hard Rock")) && rocks(Some(0.), Some("Rock")));
        assert!(!rocks(Some(3.9), Some("Dance")) && !rocks(Some(-2.), Some("Rock")) && !rocks(Some(0.5), None) && !rocks(None, None));
        assert!(rocks(Some(2.), None) && rocks(Some(1.), Some("Alternative")) && !rocks(Some(1.), Some("Hip-Hop/Rap")));
    }
    #[test]
    fn names_go_there_and_back() {
        for n in Night::ALL {
            assert_eq!(Night::from_name(n.name()), Some(n));
        }
    }
}

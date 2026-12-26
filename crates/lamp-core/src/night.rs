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
    Meet,
    Club,
    Hall,
    Lounge,
    Den,
    Beach,
    Wedding,
    Camp,
}
impl Night {
    pub const ALL: [Night; 15] = [Night::Rave, Night::Band, Night::Rap, Night::Gulf, Night::Wedding, Night::Meet, Night::Club, Night::Disco, Night::Pop, Night::Beach, Night::Lounge, Night::Den, Night::Hall, Night::Camp, Night::Yard];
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
            Night::Meet => "phonk",
            Night::Club => "techno",
            Night::Hall => "orchestra",
            Night::Lounge => "jazz",
            Night::Den => "lo-fi",
            Night::Beach => "beach",
            Night::Wedding => "wedding",
            Night::Camp => "campfire",
        }
    }
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|n| n.name() == s)
    }
}
impl Night {
    /// Do people wait for the drop here? Everywhere else they dance as soon as there are drums.
    pub fn waits(self) -> bool {
        matches!(self, Night::Rave | Night::Band)
    }
    /// Does it go better with headlamps than with the sun? (for the drift)
    pub fn late(self) -> bool {
        matches!(self, Night::Rave | Night::Band | Night::Meet | Night::Club | Night::Den | Night::Lounge | Night::Hall)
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
/// Drifting music: who makes it, and what it's called.
const PHONK: &str = "phonk|kordhell|dvrst|interworld|hensonn|s3bzs|moondeity|ghostface playa|lxst cxntury|kaito shoma|shadxwbxrn|eternxlkz|mxzi|mc orsen|nueki|tolchonov|isq|zodivk|sma$her|sma$h|kslv noh|vøj|narvent|playaphonk|freddie dredd|soudiere|montagem|automotivo|mtg|bruxaria|dxvn|ryan gosling drive|slowboy|yb wasg'ood|akiaura|fyex|crystalkiller|hr. troels|ogryzek|sayfalse|repsaj|crazy mano|scythermane|roland jones|hxvrmxn|g3ox_em|pr funk|devilish trio|bearded legend|1nonly|killa bunnies|gxmz|zwette phonk";
/// Whose nights are long and dark, whatever a shop calls it.
const CLUB: &str = "boris brejcha|charlotte de witte|amelie lens|peggy gou|fred again|black coffee|anyma|keinemusik|adam port|&me|rampa|vintage culture|disclosure|carl cox|adam beyer|reinier zonneveld|i hate models|sara landry|nico moreno|mau p|john summit|dom dolla|chris lake|solomun|tale of us|artbat|kaytranada|fisher|kerri chandler|frankie knuckles|green velvet|nina kraviz|ben klock|marcel dettmann|jeff mills|robert hood|richie hawtin|plastikman|klangkarussell|paul kalkbrenner|stephan bodzin|worakls|n'to|hot since 82|patrick topping|eli brown|maceo plex|kolsch|kölsch|bicep|four tet|overmono|ross from friends|lsdxoxo|vtss|999999999|hi-lo|space 92|umek|deborah de luca|pan-pot|enrico sangiuliano|mochakk|cloonee|michael bibi|franky rizardo|purple disco machine|meduza|gorgon city|duke dumont|chris stussy|skream|conducta|interplanetary criminal|eliza rose|sammy virji|salute";
/// Music to do nothing to.
const QUIET: &str = "lofi|lo-fi|lo fi|chillhop|chilledcow|study beats|sleepy|nujabes|jinsang|idealism|tomppabeats|potsu|kudasai|sleepy fish|in love with a ghost|saib|philanthrope|rook1e|mondo loops|kupla|purrple cat|homeless on earth|j'san|bsd.u|fun boy|øfdream|powfu";
/// People who write for an orchestra, and those who play it.
const SCORE: &str = "hans zimmer|john williams|ramin djawadi|ludwig göransson|ludwig goransson|joe hisaishi|久石譲|howard shore|hildur guðnadóttir|two steps from hell|thomas bergersen|max richter|ludovico einaudi|yiruma|hiroyuki sawano|澤野弘之|ennio morricone|jeremy soule|alan menken|danny elfman|james horner|james newton howard|alexandre desplat|john powell|michael giacchino|bear mccreary|clint mansell|cliff martinez|jóhann jóhannsson|dario marianelli|rachel portman|yann tiersen|philip glass|ólafur arnalds|olafur arnalds|nils frahm|audiomachine|epic score|gustavo santaolalla|austin wintory|christopher larkin|orchestra|philharmonic|symphony|ensemble|quartet|beethoven|mozart|chopin|tchaikovsky|vivaldi|debussy|bach|rachmaninoff|satie|liszt|omar khairat|عمر خيرت|yanni";

fn has(s: &str, list: &str) -> bool {
    list.split('|').any(|w| {
        let n = w.chars().count();
        if n <= 6 { s.split(|c: char| !c.is_alphanumeric()).any(|p| p == w) } else { s.contains(w) }
    })
}
fn script(s: &str, from: char, to: char) -> bool {
    s.chars().filter(|c| (from..=to).contains(c)).count() >= 2
}

/// Rappers whose songs shops put anywhere: NOKIA is R&B there.
const RAPPERS: &str = "drake|travis scott|kanye west|ye|future|metro boomin|21 savage|kendrick lamar|j. cole|playboi carti|lil uzi vert|lil baby|gunna|young thug|a$ap rocky|asap rocky|lil wayne|nicki minaj|cardi b|megan thee stallion|doechii|glorilla|latto|ice spice|baby keem|don toliver|yeat|ken carson|destroy lonely|jack harlow|eminem|50 cent|jay-z|snoop dogg|dr. dre|2pac|the notorious b.i.g.|wiz khalifa|meek mill|big sean|central cee|dave|stormzy|skepta|pop smoke|juice wrld|xxxtentacion|lil tecca|nle choppa|kodak black|dababy|roddy ricch|offset|quavo|migos|tyler, the creator|denzel curry|jid|joey bada$$|freddie gibbs|vince staples|freek|marwan pablo|wegz|marwan moussa|afroto|shabjdeed";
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
    if has(&all, PHONK) || any(&["phonk"]) {
        return Night::Meet;
    }
    if has(&all, QUIET) || any(&["lo-fi", "lofi", "chillhop", "downtempo"]) {
        return Night::Den;
    }
    let arabic = script(&all, '\u{0621}', '\u{064a}') || any(&["arab", "worldwide", "middle east"]);
    if any(&["khaleeji", "khaliji", "gulf", "shailat", "jalsat", "emirati", "saudi", "kuwait"]) || has(&who, GULF) && (arabic || k.is_empty() || any(&["pop", "folk", "world"])) {
        return Night::Gulf;
    }
    if any(&["k-pop", "korean", "j-pop", "boy band", "girl group"]) || script(&all, '\u{ac00}', '\u{d7a3}') {
        return Night::Pop;
    }
    let rapped = any(&["hip-hop", "hip hop", "rap", "trap", "drill"]);
    if arabic && !rapped || any(&["levant", "egypt", "dabke", "maghreb", "raï", "chaabi"]) {
        // the slow ones are for lighters
        return if ear.slow { Night::Rave } else { Night::Wedding };
    }
    if any(&["classical", "opera", "orchestra", "choral", "chamber", "symphon", "original score", "score"]) || has(&who, SCORE) && (k.is_empty() || any(&["soundtrack", "new age", "instrumental", "classical", "world", "easy listening", "piano", "anime"])) {
        return Night::Hall;
    }
    if any(&["disco", "funk", "boogie", "motown"]) {
        return Night::Disco;
    }
    if any(&["latin", "reggae", "dancehall", "afro", "amapiano", "salsa", "bachata", "tropical", "soca", "urbano", "samba", "sertanejo", "mpb", "cumbia", "merengue", "caribbean", "african"]) {
        return Night::Beach;
    }
    if any(&["jazz", "blues", "bossa", "swing", "lounge", "easy listening", "vocal", "big band"]) {
        return Night::Lounge;
    }
    if !k.contains("rock") && any(&["techno", "house", "minimal", "garage"]) || has(&who, CLUB) && (k.is_empty() || any(&["dance", "electronic", "pop"])) {
        return Night::Club;
    }
    if any(&["country", "folk", "singer/songwriter", "acoustic", "bluegrass", "americana", "new age", "ambient"]) {
        return Night::Camp;
    }
    // sad rap stays where the lighters are
    if any(&["hip-hop", "hip hop", "rap", "trap", "drill", "grime"]) {
        return if ear.slow { Night::Rave } else { Night::Rap };
    }
    let first = who.split([',', '&', ';']).next().unwrap_or_default().trim();
    if !ear.slow && (k.is_empty() || any(&["r&b", "soul", "pop"])) && (RAPPERS.split('|').any(|r| r == first) || who.starts_with("tyler, the creator")) {
        return Night::Rap;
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
        assert_eq!(n(e(-3., 0., false), "Amr Diab", "Nour El Ein", Some("Arabic")), Night::Wedding);
        assert_eq!(n(e(-3., 0., true), "Wael Kfoury", "Law Hobna Ghalta", Some("Arabic")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Anyone", "Song", Some("Khaleeji")), Night::Gulf);
        assert_eq!(n(e(-3., 0., false), "Hard Bass School", "Narkotik Kal", Some("Dance")), Night::Yard);
        assert_eq!(n(Ear { bpm: 150., ..e(-3., 0., false) }, "Кто-то", "Песня", Some("Dance")), Night::Yard);
        assert_eq!(n(e(-3., 0., false), "BLACKPINK", "뚜두뚜두", Some("K-Pop")), Night::Pop);
        assert_eq!(n(e(-3., 0., false), "Chic", "Good Times", Some("Disco")), Night::Disco);
        assert_eq!(n(e(-3., 0., false), "Boris Brejcha", "Gravity", Some("Dance")), Night::Club);
        assert_eq!(n(e(-3., 0., false), "Kordhell", "Murder in My Mind", Some("Dance")), Night::Meet);
        assert_eq!(n(e(-3., 0., false), "MXZI", "MONTAGEM TOMADA", Some("Brazilian")), Night::Meet);
        assert_eq!(n(e(-3., 0., false), "Hans Zimmer", "Time", Some("Soundtrack")), Night::Hall);
        assert_eq!(n(e(-3., 0., false), "Idina Menzel", "Let It Go", Some("Soundtrack")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Bad Bunny", "DtMF", Some("Latin")), Night::Beach);
        assert_eq!(n(e(-3., 0., true), "potsu", "just friends", Some("Hip-Hop/Rap")), Night::Den);
        assert_eq!(n(e(-3., 0., false), "Marwan Pablo", "فري", Some("Hip-Hop/Rap")), Night::Rap);
        assert_eq!(n(e(-3., 0., true), "Bon Iver", "Skinny Love", Some("Folk")), Night::Camp);
        assert_eq!(n(e(-3., 0., false), "Miles Davis", "So What", Some("Jazz")), Night::Lounge);
        assert_eq!(n(e(-3., 0., true), "SZA", "Nobody Gets Me", Some("R&B/Soul")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Beyonce", "CUFF IT", Some("R&B/Soul")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Drake", "NOKIA", Some("R&B/Soul")), Night::Rap);
        assert_eq!(n(e(-3., 0., true), "Drake", "Marvins Room", Some("R&B/Soul")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Drake", "Flight's Booked", Some("Dance")), Night::Rave);
        assert_eq!(n(e(-3., 0., false), "Rihanna, Drake", "Work", Some("Pop")), Night::Rave);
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

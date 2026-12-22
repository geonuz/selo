//! The CLIP text tower only understands English: known Korean words are translated, the others are reported.

/// Korean words and their English. An empty translation drops the word.
const GLOSSARY: &[(&str, &str)] = &[
    ("신부대기실", "bride in bridal waiting room"),
    ("신부 대기실", "bride in bridal waiting room"),
    ("신부 입장", "bride walking down the aisle"),
    ("신랑 입장", "groom walking down the aisle"),
    ("신랑 신부", "bride and groom"),
    ("신랑신부", "bride and groom"),
    ("결혼 반지", "wedding ring"),
    ("결혼반지", "wedding ring"),
    ("반지 교환", "exchange of wedding rings"),
    ("반지교환", "exchange of wedding rings"),
    ("부케 던지기", "bouquet toss"),
    ("부케던지기", "bouquet toss"),
    ("플라워 샤워", "flower petal toss"),
    ("플라워샤워", "flower petal toss"),
    ("웨딩 드레스", "wedding dress"),
    ("웨딩드레스", "wedding dress"),
    ("웨딩 케이크", "wedding cake"),
    ("웨딩케이크", "wedding cake"),
    ("원판 사진", "formal group photo"),
    ("원판사진", "formal group photo"),
    ("원판", "formal group photo"),
    ("단체 사진", "group photo"),
    ("단체사진", "group photo"),
    ("가족 사진", "family photo"),
    ("가족사진", "family photo"),
    ("커플 사진", "couple portrait"),
    ("커플사진", "couple portrait"),
    ("나비 넥타이", "bow tie"),
    ("나비넥타이", "bow tie"),
    ("흑백 사진", "black and white"),
    ("촛불 끄기", "blowing out birthday candles"),
    ("웃는 얼굴", "smiling face"),
    ("신부", "bride"),
    ("신랑", "groom"),
    ("커플", "couple"),
    ("부부", "couple"),
    ("혼주", "parents in traditional hanbok"),
    ("부모님", "parents"),
    ("아버지", "father"),
    ("어머니", "mother"),
    ("아빠", "father"),
    ("엄마", "mother"),
    ("할아버지", "grandfather"),
    ("할머니", "grandmother"),
    ("가족", "family"),
    ("아기", "baby"),
    ("아가", "baby"),
    ("아이", "child"),
    ("아이들", "children"),
    ("어린이", "child"),
    ("하객", "wedding guests"),
    ("친구", "friends"),
    ("친구들", "friends"),
    ("들러리", "bridesmaids"),
    ("주례", "officiant"),
    ("축가", "wedding singer"),
    ("남자", "man"),
    ("여자", "woman"),
    ("강아지", "dog"),
    ("반려견", "dog"),
    ("고양이", "cat"),
    ("부케", "bouquet of flowers"),
    ("꽃다발", "bouquet of flowers"),
    ("꽃잎", "flower petals"),
    ("꽃", "flowers"),
    ("반지", "ring"),
    ("케이크", "cake"),
    ("샴페인", "champagne"),
    ("건배", "toast"),
    ("촛불", "candles"),
    ("초", "candle"),
    ("테이블", "table"),
    ("자동차", "car"),
    ("메이크업", "makeup"),
    ("화장", "makeup"),
    ("헤어", "hairstyle"),
    ("드레스", "dress"),
    ("베일", "veil"),
    ("면사포", "veil"),
    ("턱시도", "tuxedo"),
    ("정장", "suit"),
    ("수트", "suit"),
    ("한복", "traditional korean hanbok"),
    ("구두", "shoes"),
    ("신발", "shoes"),
    ("셔츠", "shirt"),
    ("자켓", "jacket"),
    ("코트", "coat"),
    ("모자", "hat"),
    ("넥타이", "tie"),
    ("안경", "glasses"),
    ("선글라스", "sunglasses"),
    ("돌잡이", "korean first birthday doljabi ceremony"),
    ("돌상", "korean first birthday table"),
    ("돌잔치", "first birthday party"),
    ("백일", "baby hundred day celebration"),
    ("본식", "wedding ceremony"),
    ("결혼식", "wedding ceremony"),
    ("예식장", "wedding hall"),
    ("연회장", "banquet hall"),
    ("피로연", "wedding reception"),
    ("교회", "church"),
    ("성당", "church"),
    ("야외", "outdoors"),
    ("정원", "garden"),
    ("공원", "park"),
    ("바다", "sea"),
    ("해변", "beach"),
    ("산", "mountain"),
    ("숲", "forest"),
    ("노을", "sunset"),
    ("일몰", "sunset"),
    ("입장", "walking down the aisle"),
    ("행진", "wedding recessional"),
    ("축배", "toast"),
    ("뽀뽀", "kiss"),
    ("키스", "kiss"),
    ("포옹", "hug"),
    ("미소", "smiling"),
    ("웃음", "laughing"),
    ("눈물", "tears"),
    ("감동", "emotional moment"),
    ("연설", "speech"),
    ("축사", "speech"),
    ("춤", "dancing"),
    ("뒷모습", "from behind"),
    ("실루엣", "silhouette"),
    ("역광", "backlit"),
    ("흑백", "black and white"),
    ("밤", "night"),
    ("비", "rain"),
    ("눈", "snow"),
    ("빨간", "red"),
    ("빨강", "red"),
    ("빨간색", "red"),
    ("파란", "blue"),
    ("파랑", "blue"),
    ("파란색", "blue"),
    ("초록", "green"),
    ("초록색", "green"),
    ("녹색", "green"),
    ("노란", "yellow"),
    ("노랑", "yellow"),
    ("노란색", "yellow"),
    ("검은", "black"),
    ("검정", "black"),
    ("검은색", "black"),
    ("하얀", "white"),
    ("하양", "white"),
    ("흰", "white"),
    ("흰색", "white"),
    ("분홍", "pink"),
    ("분홍색", "pink"),
    ("핑크", "pink"),
    ("보라", "purple"),
    ("보라색", "purple"),
    ("주황", "orange"),
    ("주황색", "orange"),
    ("회색", "gray"),
    ("갈색", "brown"),
    ("금색", "gold"),
    ("골드", "gold"),
    ("은색", "silver"),
    ("실버", "silver"),
    ("베이지", "beige"),
    // People
    ("임산부", "pregnant woman"),
    ("임신", "pregnant woman"),
    ("만삭", "pregnant woman"),
    ("산모", "pregnant woman"),
    ("신생아", "newborn baby"),
    ("사람", "person"),
    ("인물", "person"),
    ("한 사람", "one person"),
    ("혼자", "one person alone"),
    ("두 사람", "two people"),
    ("둘", "two people"),
    ("세 사람", "three people"),
    ("여러 사람", "group of people"),
    ("많은 사람", "crowd of people"),
    ("군중", "crowd of people"),
    ("관객", "audience"),
    ("손님", "guests"),
    ("신혼부부", "newlyweds"),
    ("연인", "couple"),
    ("남편", "husband"),
    ("아내", "wife"),
    ("아들", "son"),
    ("딸", "daughter"),
    ("형제", "brothers"),
    ("자매", "sisters"),
    ("남매", "brother and sister"),
    ("쌍둥이", "twins"),
    ("조부모", "grandparents"),
    ("손자", "grandson"),
    ("손녀", "granddaughter"),
    ("남성", "man"),
    ("여성", "woman"),
    ("소년", "boy"),
    ("소녀", "girl"),
    ("학생", "students"),
    ("선생님", "teacher"),
    ("사회자", "host with a microphone"),
    ("사진사", "photographer"),
    ("사진작가", "photographer"),
    // Faces and actions
    ("눈 감은", "closed eyes"),
    ("눈감은", "closed eyes"),
    ("눈을 감은", "closed eyes"),
    ("눈 감긴", "closed eyes"),
    ("눈이 감긴", "closed eyes"),
    ("눈 감고", "closed eyes"),
    ("눈을 감고", "closed eyes"),
    ("웃는", "smiling"),
    ("웃고", "smiling"),
    ("우는", "crying"),
    ("울고", "crying"),
    ("행복", "happy"),
    ("즐거운", "happy"),
    ("슬픈", "sad"),
    ("놀란", "surprised"),
    ("춤추는", "dancing"),
    ("춤추고", "dancing"),
    ("댄스", "dancing"),
    ("달리는", "running"),
    ("달리기", "running"),
    ("뛰는", "running"),
    ("뛰어가는", "running"),
    ("점프", "jumping"),
    ("걷는", "walking"),
    ("걷고", "walking"),
    ("걸어가는", "walking"),
    ("산책", "walking"),
    ("앉은", "sitting"),
    ("앉아", "sitting"),
    ("서 있는", "standing"),
    ("누운", "lying down"),
    ("누워", "lying down"),
    ("자는", "sleeping"),
    ("잠든", "sleeping"),
    ("안아주는", "hugging"),
    ("껴안은", "hugging"),
    ("껴안고", "hugging"),
    ("안고", "holding in arms"),
    ("손잡은", "holding hands"),
    ("손 잡은", "holding hands"),
    ("손잡고", "holding hands"),
    ("손 잡고", "holding hands"),
    ("노래", "singing"),
    ("먹는", "eating"),
    ("먹고", "eating"),
    ("마시는", "drinking"),
    ("박수", "clapping"),
    ("박수치는", "clapping"),
    ("인사", "greeting"),
    ("큰절", "deep bow in traditional korean hanbok"),
    ("기도", "praying"),
    ("노는", "playing"),
    ("놀고", "playing"),
    ("놀이", "playing"),
    ("던지는", "throwing"),
    ("수영", "swimming"),
    ("포즈", "posing"),
    ("셀카", "selfie"),
    ("손하트", "heart hand gesture"),
    ("하트", "heart"),
    ("브이", "peace sign"),
    ("바라보는", "looking"),
    ("보는", "looking"),
    ("마주 보는", "looking at each other"),
    ("마주보는", "looking at each other"),
    ("축하", "celebration"),
    // Events
    ("결혼", "wedding"),
    ("웨딩", "wedding"),
    ("약혼", "engagement"),
    ("프로포즈", "marriage proposal"),
    ("폐백", "korean traditional wedding ceremony"),
    ("전통혼례", "korean traditional wedding ceremony"),
    ("돌사진", "korean first birthday baby portrait"),
    ("생일", "birthday"),
    ("생일 파티", "birthday party"),
    ("생일파티", "birthday party"),
    ("환갑", "60th birthday celebration"),
    ("칠순", "70th birthday celebration"),
    ("팔순", "80th birthday celebration"),
    ("졸업", "graduation"),
    ("졸업식", "graduation ceremony"),
    ("입학식", "school entrance ceremony"),
    ("파티", "party"),
    ("축제", "festival"),
    ("행사", "event"),
    ("공연", "performance on stage"),
    ("콘서트", "concert"),
    ("운동회", "school sports day"),
    ("운동", "sports"),
    ("축구", "soccer"),
    ("여행", "travel"),
    ("캠핑", "camping"),
    ("소풍", "picnic"),
    ("크리스마스", "christmas"),
    ("크리스마스 트리", "christmas tree"),
    ("핼러윈", "halloween"),
    ("할로윈", "halloween"),
    // Food
    ("음식", "food"),
    ("요리", "food"),
    ("식사", "meal"),
    ("밥", "meal"),
    ("접시", "plate"),
    ("뷔페", "buffet"),
    ("과일", "fruit"),
    ("사과", "apple"),
    ("딸기", "strawberries"),
    ("호박", "pumpkin"),
    ("채소", "vegetables"),
    ("고기", "meat"),
    ("디저트", "dessert"),
    ("빵", "bread"),
    ("떡", "korean rice cake"),
    ("쿠키", "cookies"),
    ("아이스크림", "ice cream"),
    ("와인", "wine"),
    ("맥주", "beer"),
    ("술", "alcoholic drinks"),
    ("커피", "coffee"),
    ("음료", "drinks"),
    ("컵", "cup"),
    ("술잔", "wine glass"),
    ("와인잔", "wine glass"),
    // Things
    ("선물", "gift"),
    ("편지", "letter"),
    ("카드", "card"),
    ("청첩장", "wedding invitation"),
    ("풍선", "balloons"),
    ("장식", "decoration"),
    ("리본", "ribbon"),
    ("꽃가루", "confetti"),
    ("불꽃놀이", "fireworks"),
    ("폭죽", "confetti"),
    ("조명", "lights"),
    ("액자", "picture frame"),
    ("인형", "doll"),
    ("곰인형", "teddy bear"),
    ("장난감", "toys"),
    ("책", "book"),
    ("의자", "chair"),
    ("소파", "sofa"),
    ("침대", "bed"),
    ("거울", "mirror"),
    ("창문", "window"),
    ("창가", "by the window"),
    ("문", "door"),
    ("계단", "stairs"),
    ("우산", "umbrella"),
    ("가방", "bag"),
    ("시계", "watch"),
    ("마이크", "microphone"),
    ("피아노", "piano"),
    ("기타", "guitar"),
    ("바이올린", "violin"),
    ("악기", "musical instrument"),
    ("카메라", "camera"),
    ("휴대폰", "phone"),
    ("핸드폰", "phone"),
    ("스마트폰", "phone"),
    ("유모차", "stroller"),
    ("차", "car"),
    ("웨딩카", "wedding car"),
    ("자전거", "bicycle"),
    ("오토바이", "motorcycle"),
    ("버스", "bus"),
    ("기차", "train"),
    ("비행기", "airplane"),
    ("보트", "boat"),
    // Clothes
    ("옷", "clothes"),
    ("치마", "skirt"),
    ("바지", "pants"),
    ("청바지", "jeans"),
    ("원피스", "dress"),
    ("티셔츠", "t-shirt"),
    ("교복", "school uniform"),
    ("학사모", "graduation cap"),
    ("하이힐", "high heels"),
    ("맨발", "barefoot"),
    ("수영복", "swimsuit"),
    ("귀걸이", "earrings"),
    ("목걸이", "necklace"),
    ("왕관", "crown"),
    ("티아라", "tiara"),
    ("장갑", "gloves"),
    // Animals
    ("동물", "animal"),
    ("반려동물", "pet"),
    ("애완동물", "pet"),
    ("개", "dog"),
    ("말", "horse"),
    ("말 타는", "riding a horse"),
    ("승마", "riding a horse"),
    ("토끼", "rabbit"),
    ("오리", "duck"),
    ("갈매기", "seagull"),
    ("나비", "butterfly"),
    ("물고기", "fish"),
    // Nature and places
    ("하늘", "sky"),
    ("구름", "clouds"),
    ("별", "stars"),
    ("달", "moon"),
    ("태양", "sun"),
    ("햇빛", "sunlight"),
    ("햇살", "sunlight"),
    ("해돋이", "sunrise"),
    ("일출", "sunrise"),
    ("석양", "sunset"),
    ("해질녘", "sunset"),
    ("파도", "waves"),
    ("모래", "sand"),
    ("바닷가", "beach"),
    ("호수", "lake"),
    ("강", "river"),
    ("강가", "riverside"),
    ("계곡", "valley"),
    ("폭포", "waterfall"),
    ("섬", "island"),
    ("들판", "field"),
    ("풀밭", "grass field"),
    ("잔디", "grass"),
    ("잔디밭", "lawn"),
    ("나무", "trees"),
    ("나뭇잎", "leaves"),
    ("장미", "roses"),
    ("튤립", "tulips"),
    ("해바라기", "sunflowers"),
    ("벚꽃", "cherry blossoms"),
    ("꽃밭", "flower field"),
    ("단풍", "autumn leaves"),
    ("낙엽", "fallen autumn leaves"),
    ("갈대", "reeds"),
    ("억새", "silver grass"),
    ("눈사람", "snowman"),
    ("눈 오는", "snowing"),
    ("눈 내리는", "snowing"),
    ("비 오는", "raining"),
    ("비 내리는", "raining"),
    ("길", "road"),
    ("도로", "road"),
    ("거리", "street"),
    ("골목", "alley"),
    ("다리", "bridge"),
    ("도시", "city"),
    ("건물", "building"),
    ("야경", "city at night"),
    ("집", "house"),
    ("방", "room"),
    ("거실", "living room"),
    ("부엌", "kitchen"),
    ("주방", "kitchen"),
    ("실내", "indoors"),
    ("실외", "outdoors"),
    ("스튜디오", "photo studio"),
    ("카페", "cafe"),
    ("식당", "restaurant"),
    ("레스토랑", "restaurant"),
    ("호텔", "hotel"),
    ("학교", "school"),
    ("놀이터", "playground"),
    ("놀이공원", "amusement park"),
    ("수영장", "swimming pool"),
    ("농장", "farm"),
    ("무대", "stage"),
    ("한옥", "traditional korean house"),
    ("고궁", "korean palace"),
    ("경복궁", "korean palace"),
    // Time
    ("봄", "spring"),
    ("여름", "summer"),
    ("가을", "autumn"),
    ("겨울", "winter"),
    ("아침", "morning"),
    ("낮", "daytime"),
    ("저녁", "evening"),
    // Framing
    ("얼굴", "face"),
    ("손", "hands"),
    ("발", "feet"),
    ("클로즈업", "close-up"),
    ("전신", "full body"),
    ("옆모습", "side profile"),
    ("그림자", "shadow"),
    ("풍경", "landscape"),
    ("독사진", "portrait of one person"),
    ("증명사진", "id photo"),
    ("흐린", "blurry"),
    ("흔들린", "blurry"),
    ("어두운", "dark"),
    ("밝은", "bright"),
    // Words that say nothing about the picture
    ("사진", ""),
    ("모습", ""),
    ("장면", ""),
    ("컷", ""),
    ("스냅", ""),
    ("있는", ""),
    ("하는", ""),
    ("찍은", ""),
    ("나온", ""),
    ("보이는", ""),
    ("함께", ""),
    ("같이", ""),
    ("입은", ""),
    ("신은", ""),
    ("쓴", ""),
    ("낀", ""),
    ("든", ""),
    ("들고", ""),
    ("그리고", ""),
    ("앞", ""),
    ("옆", ""),
    ("뒤", ""),
    ("위", ""),
    ("아래", ""),
    ("안에", ""),
    ("안에서", ""),
    ("속", ""),
    ("때", ""),
    ("날", ""),
    ("중인", ""),
];

const COLOURS: &[&str] = &[
    "red", "blue", "green", "yellow", "black", "white", "pink", "rose", "purple", "orange", "gray", "grey", "brown",
    "gold", "silver", "beige",
];

fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

fn lookup(key: &str) -> Option<&'static str> {
    GLOSSARY.iter().find(|(k, _)| *k == key).map(|&(_, en)| en)
}

/// The word itself, then without its ending ("신부가", "축하하는"), then without the plural ("하객들이").
fn translate_word(word: &str) -> Option<&'static str> {
    const ENDINGS: &[&str] = &[
        "에서", "으로", "이랑", "하고", "에게", "하는", "은", "는", "이", "가", "을", "를", "의", "에", "와", "과",
        "랑", "로", "도", "만", "한",
    ];
    let stems = || std::iter::once(word).chain(ENDINGS.iter().filter_map(|e| word.strip_suffix(e)));
    stems().find_map(lookup).or_else(|| stems().filter_map(|s| s.strip_suffix("들")).find_map(lookup))
}

/// A colour goes with the word after it.
#[derive(Default)]
struct Items {
    list: Vec<String>,
    colour: Option<String>,
}

impl Items {
    fn push(&mut self, item: &str) {
        if COLOURS.contains(&item) {
            self.list.extend(self.colour.replace(item.to_string()));
        } else {
            self.list.push(match self.colour.take() {
                Some(colour) => format!("{colour} {item}"),
                None => item.to_string(),
            });
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.list.extend(self.colour.take());
        self.list
    }
}

#[derive(Debug, PartialEq)]
pub struct Prompt {
    /// `None` when no word of the search is understood.
    pub text: Option<String>,
    /// Korean words that are not in the glossary.
    pub unknown: Vec<String>,
}

pub fn to_clip_prompt(query: &str) -> Prompt {
    if !query.contains(is_hangul) {
        return Prompt { text: Some(query.trim().to_string()), unknown: Vec::new() };
    }
    let lower = query.to_lowercase();
    let words: Vec<&str> =
        lower.split(|c: char| c.is_whitespace() || "'’‘“”,;.!?\"«»()".contains(c)).filter(|w| !w.is_empty()).collect();
    let mut items = Items::default();
    let mut unknown = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let phrase = (2..=4.min(words.len() - i)).rev().find_map(|n| Some((n, lookup(&words[i..i + n].join(" "))?)));
        let (n, en) = phrase.unwrap_or((1, translate_word(words[i]).unwrap_or(words[i])));
        if en.contains(is_hangul) {
            unknown.push(en.to_string());
        } else if !en.is_empty() {
            items.push(en);
        }
        i += n;
    }
    let items = items.finish();
    Prompt { text: (!items.is_empty()).then(|| format!("a photo of {}", items.join(", "))), unknown }
}

#[cfg(test)]
mod tests {
    use super::to_clip_prompt;

    fn prompt(query: &str) -> String {
        let prompt = to_clip_prompt(query);
        assert!(prompt.unknown.is_empty(), "{query}: {:?}", prompt.unknown);
        prompt.text.unwrap()
    }

    #[test]
    fn glossary_keys_are_lower_case_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (key, _) in super::GLOSSARY {
            assert_eq!(&key.to_lowercase(), key, "{key}");
            assert!(seen.insert(key), "duplicate key {key}");
        }
    }

    #[test]
    fn translates_korean_event_queries() {
        assert_eq!(prompt("신부 부케"), "a photo of bride, bouquet of flowers");
        assert_eq!(prompt("신부대기실"), "a photo of bride in bridal waiting room");
        assert_eq!(prompt("빨간 한복"), "a photo of red traditional korean hanbok");
        assert_eq!(prompt("돌잡이 아기"), "a photo of korean first birthday doljabi ceremony, baby");
        assert_eq!(prompt("원판사진"), "a photo of formal group photo");
        assert_eq!(prompt("신부가 부케를"), "a photo of bride, bouquet of flowers");
        assert_eq!(prompt("하얀 웨딩드레스 뒷모습"), "a photo of white wedding dress, from behind");
        assert_eq!(prompt("눈 감은 사람"), "a photo of closed eyes, person");
        assert_eq!(prompt("하객들이 축하하는 사진"), "a photo of wedding guests, celebration");
        assert_eq!(prompt("아들과 말"), "a photo of son, horse");
    }

    #[test]
    fn unknown_korean_words_are_reported_and_left_out() {
        let known_and_not = to_clip_prompt("민수 신부");
        assert_eq!(known_and_not.text.as_deref(), Some("a photo of bride"));
        assert_eq!(known_and_not.unknown, ["민수"]);
        let nothing_known = to_clip_prompt("민수 사진");
        assert_eq!(nothing_known.text, None);
        assert_eq!(nothing_known.unknown, ["민수"]);
    }

    #[test]
    fn other_queries_reach_the_model_unchanged() {
        for query in [
            "a bride holding flowers",
            "hut in the forest",
            "people who see the bride",
            "bride in robe",
            "couple on the beach",
            "Léa et Thomas",
        ] {
            assert_eq!(prompt(&format!(" {query} ")), query);
        }
        assert_eq!(prompt("신부 red dress"), "a photo of bride, red dress");
    }
}

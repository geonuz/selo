//! SigLIP 2 reads Korean, but not these event words: they are replaced by their English.

const UNKNOWN_TO_THE_MODEL: &[(&str, &str)] = &[
    ("신부 입장", "bride walking down the aisle"),
    ("신랑 입장", "groom walking down the aisle"),
    ("원판 사진", "formal group photo"),
    ("원판사진", "formal group photo"),
    ("원판", "formal group photo"),
    ("눈을 감은", "closed eyes"),
    ("눈 감은", "closed eyes"),
    ("혼주", "parents of the bride in hanbok"),
    ("하객", "wedding guests"),
    ("손님", "guests"),
    ("들러리", "bridesmaids"),
    ("주례", "wedding officiant"),
    ("사회자", "host with a microphone"),
    ("베일", "veil"),
    ("면사포", "veil"),
    ("본식", "wedding ceremony"),
    ("예식장", "wedding hall"),
    ("피로연", "wedding reception"),
    ("입장", "walking down the aisle"),
    ("행진", "walking down the aisle"),
    ("축배", "toast"),
    ("뽀뽀", "kiss"),
    ("감동", "emotional moment"),
    ("만삭", "pregnant woman"),
    ("산모", "pregnant woman"),
    ("자매", "sisters"),
    ("남매", "brother and sister"),
    ("손자", "grandson"),
    ("손녀", "granddaughter"),
    ("하양", "white"),
    ("둘", "two people"),
    ("안아주는", "hugging"),
    ("안고", "holding in arms"),
    ("걸어가는", "walking"),
    ("바라보는", "looking"),
    ("마주보는", "looking at each other"),
    ("박수", "clapping"),
    ("박수치는", "clapping"),
    ("인사", "bowing"),
    ("큰절", "deep bow in hanbok"),
    ("브이", "peace sign"),
    ("환갑", "60th birthday party"),
    ("칠순", "70th birthday party"),
    ("팔순", "80th birthday party"),
    ("소풍", "picnic"),
    ("전신", "full body"),
    ("독사진", "portrait of one person"),
    ("흔들린", "blurry"),
];

fn lookup(key: &str) -> Option<&'static str> {
    UNKNOWN_TO_THE_MODEL.iter().find(|(k, _)| *k == key).map(|&(_, en)| en)
}

/// The word itself, then without its ending ("하객이", "하객들", "하객들이").
fn translate_word(word: &str) -> Option<&'static str> {
    const ENDINGS: &[&str] = &[
        "에서", "으로", "이랑", "하고", "에게", "하는", "사진", "은", "는", "이", "가", "을", "를", "의", "에", "와",
        "과", "랑", "로", "도", "만",
    ];
    let stems = || std::iter::once(word).chain(ENDINGS.iter().filter_map(|e| word.strip_suffix(e)));
    stems().find_map(lookup).or_else(|| stems().filter_map(|s| s.strip_suffix("들")).find_map(lookup))
}

pub fn rephrase(query: &str) -> String {
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        if let Some(en) = words.get(i..i + 2).and_then(|pair| lookup(&pair.join(" "))) {
            out.push(en);
            i += 2;
        } else {
            out.push(translate_word(words[i]).unwrap_or(words[i]));
            i += 1;
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::rephrase;

    #[test]
    fn event_words_the_model_does_not_know_become_english() {
        assert_eq!(rephrase("하객"), "wedding guests");
        assert_eq!(rephrase("하객들이 웃는 사진"), "wedding guests 웃는 사진");
        assert_eq!(rephrase("신랑  입장"), "groom walking down the aisle");
        assert_eq!(rephrase("만삭사진"), "pregnant woman");
        assert_eq!(rephrase("눈을 감은 사람"), "closed eyes 사람");
    }

    #[test]
    fn everything_else_reaches_the_model_unchanged() {
        for query in ["신부 부케", "인사동 거리", "둘레길", "a bride holding flowers", "Léa et Thomas", ""]
        {
            assert_eq!(rephrase(&format!(" {query} ")), query);
        }
    }
}

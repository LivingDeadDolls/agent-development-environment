//! 日本語の読み。漢字の入った名前を、かなやローマ字でも探せるように、macOS の辞書に聞く。

use objc2_core_foundation::{
    CFLocale, CFRange, CFString, CFStringTokenizer, CFStringTokenizerTokenType,
    kCFStringTokenizerAttributeLatinTranscription as LATIN, kCFStringTokenizerUnitWordBoundary as WORDS,
};

/// それぞれの文字の読み。単語ごとのローマ字を、空白で区切る（`rogu in wo naosu`）。記号は、そのまま残る。
/// ローマ字の書き方は macOS のものなので、探すほうでそろえる（ui/src/domain/search.ts）。
pub fn readings(texts: &[String]) -> Vec<String> {
    let whole = |text: &CFString| CFRange { location: 0, length: text.length() };
    let empty = CFString::from_str("");
    // 言語を渡さないと、漢字だけの名前は、中国語として読まれることがある
    let japanese = CFLocale::new(None, Some(&CFString::from_str("ja")));
    // SAFETY: 範囲は、渡した文字の全部
    let words =
        unsafe { CFStringTokenizer::new(None, Some(&empty), whole(&empty), WORDS | LATIN, japanese.as_deref()) };
    let read = |text: &String| {
        let Some(words) = &words else { return String::new() };
        let text = CFString::from_str(text);
        // SAFETY: 範囲は、渡した文字の全部
        unsafe { words.set_string(Some(&text), whole(&text)) };
        let mut read: Vec<String> = vec![];
        while words.advance_to_next_token() != CFStringTokenizerTokenType::None {
            let latin = words.current_token_attribute(LATIN);
            read.extend(latin.and_then(|latin| latin.downcast_ref::<CFString>().map(ToString::to_string)));
        }
        read.join(" ")
    };
    texts.iter().map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_in_latin_letters() {
        let read = readings(&["設定", "", "東京でログインを直す"].map(Into::into));
        assert_eq!(read[..2], ["settei", ""]);
        // 単語の分け方は、macOS の版で変わることがある
        assert!(read[2].starts_with("tou") && read[2].ends_with("naosu"), "{}", read[2]);
    }
}

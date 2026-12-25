//! Why something was refused, and in which languages it can be told.

use std::fmt;

/// A language the reasons are written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    TraditionalChinese,
}

impl Language {
    /// The one to use for a name such as `zh-TW`, `zh_TW.UTF-8` or `en`.
    /// Any Chinese gives Traditional Chinese, as there is no Simplified.
    pub fn of(name: &str) -> Option<Self> {
        match name.split(['-', '_', '.', '@']).next()? {
            primary if primary.eq_ignore_ascii_case("en") => Some(Self::English),
            primary if primary.eq_ignore_ascii_case("zh") => Some(Self::TraditionalChinese),
            _ => None,
        }
    }
}

/// Why an edit was refused, why a text is not well-formed, or what **Lint**
/// found. The core gives
/// the reason; the host chooses the language it is told in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Reason {
    // The tree and the text.
    AcceptOrDeclineFirst,
    NoRepair,
    ApplyFirst,
    NoTree,
    NoRawPane,
    NoSuchPlace,
    NoSuchNode,
    NothingToUndo,
    NothingToRedo,
    NothingToFormat,
    NoMatch,
    EndFilterFirst,
    OneNodeOnly,
    OtherParent,
    // What a Node can hold.
    CdataEnd,
    WriteLt,
    EmptyText,
    BothQuotes,
    NoSuchAttribute(String),
    AttributeExists(String),
    AttributeHere(String),
    BadComment,
    OtherDeclaration,
    OtherNodes,
    ChangesAround,
    EndsText(String),
    /// Like `ChangesAround`, in Markdown.
    OtherMarkdown,
    MoreThanText,
    FixedTag,
    FixedAttribute(String),
    NoNewAttribute,
    BadLevel,
    LongHeading,
    TrueOrFalse,
    InDefinition,
    NoMarkdownFormat,
    MarkdownWrap,
    MarkdownUnwrap,
    NeedsItem,
    TableShape,
    EndsComment,
    EmptyName,
    BadName(String),
    // Where a Node can stand.
    DeleteRoot,
    UnwrapLeaf,
    UnwrapRoot,
    RemarkRoot,
    RemarkComment,
    NoMarkup,
    AlreadyFirst,
    AlreadyLast,
    MoveToItself,
    MoveIntoItself,
    MoveRoot,
    TextBesideRoot,
    OnlyMiscBesideRoot,
    TextBesideText,
    JoinsTexts,
    NothingInside(String),
    AlwaysEmpty(String),
    InsideLeaf,
    ClosesNothingHere(String),
    // Why a text is not well-formed.
    ExpectedName,
    BeforeXmlDeclaration,
    DoctypeCapitals,
    NoRoot,
    ExpectedRoot,
    AfterRoot,
    ClosesNothing(String),
    UnterminatedXmlDeclaration,
    NoSpace,
    AttributeTwice(String),
    ExpectedEquals,
    UnterminatedValue,
    UnquotedValue,
    BadCharacter,
    BadReference,
    WriteAmp,
    WriteCdataEnd,
    UnterminatedComment,
    ReservedTarget,
    UnterminatedPi,
    UnterminatedSubset,
    UnterminatedDoctype,
    TooDeep(usize),
    UnterminatedStartTag,
    NoEndTag(String),
    ExpectedEndAtEof(String),
    ExpectedEnd(String, String),
    EndMatchesNothing(String),
    UnterminatedEndTag,
    UnterminatedCdata,
    /// What **Lint** found: the ID, which of the Elements with it this one
    /// is, from 1, and how many there are.
    DuplicateId(String, usize, usize),
    /// The names in the start tag and in the end tag.
    TagCase(String, String),
    Deprecated(String),
    /// What a link in the document leads to.
    NoAnchor(String),
    /// The same, in Markdown.
    NoHeading(String),
    /// The level of a heading, and of the one before it.
    HeadingSkips(usize, usize),
    NoFix,
    // What does not fit the DTD.
    OtherRoot(String, String),
    ElementNotDeclared(String),
    /// The child, its parent, and what could be in its place; that is empty
    /// when there are many.
    ElementNotAllowed(String, String, Vec<String>),
    ChildMissing(String, Vec<String>),
    MustBeEmpty(String),
    TextNotAllowed(String),
    AttributeNotDeclared(String, String),
    AttributeMissing(String, String),
    ValueNotInList(String, String, Vec<String>),
    ValueFixed(String, String),
    ValueNoName(String, String),
    NoSuchId(String),
    // Why nothing is checked against a DTD.
    DoctypeBroken,
    SubsetBroken(usize),
    DtdBroken(String, usize),
    DtdTooLarge,
    DtdNotFetched(String),
    DtdNotFound(String),
    DtdUnreadable(String),
    DtdNoFiles(String),
    /// The reason belongs to this line, from 1.
    AtLine(usize, Box<Reason>),
    /// What only a mistake in a host or in the core can cause: always English.
    Internal(String),
}

impl Reason {
    pub fn text(&self, language: Language) -> String {
        let both = |english: &str, chinese: &str| match language {
            Language::English => english.to_string(),
            Language::TraditionalChinese => chinese.to_string(),
        };
        match self {
            Self::AcceptOrDeclineFirst => both(
                "accept or decline the changes first",
                "請先接受或拒絕建議的修改",
            ),
            Self::NoRepair => both(
                "there is no change to accept or decline",
                "沒有可以接受或拒絕的修改",
            ),
            Self::ApplyFirst => both(
                "apply or cancel the changes to the text first",
                "請先套用或捨棄對文字的修改",
            ),
            Self::NoTree => both(
                "there is no tree yet: the text is empty or has errors",
                "還沒有文件樹：文字是空的，或有錯誤",
            ),
            Self::NoRawPane => both("show the text first", "請先顯示原始文字"),
            Self::NoSuchPlace => both("no such place in the text", "文字裡沒有這個位置"),
            Self::NoSuchNode => both("no such Node", "沒有這個節點"),
            Self::NothingToUndo => both("nothing to undo", "沒有可以復原的動作"),
            Self::NothingToRedo => both("nothing to redo", "沒有可以重做的動作"),
            Self::NothingToFormat => both("nothing to format", "沒有需要整理的地方"),
            Self::NoMatch => both("no match", "沒有符合項目"),
            Self::EndFilterFirst => both(
                "end the filter first: this could pass Nodes it hides",
                "請先結束篩選：移動時可能會越過被隱藏的節點",
            ),
            Self::OneNodeOnly => both(
                "this works with one Node only, and several are selected",
                "這個動作一次只能用在一個節點，現在選取了多個",
            ),
            Self::OtherParent => both(
                "only Nodes side by side in one parent can be selected together",
                "只能一起選取同一層中相鄰的節點",
            ),
            Self::CdataEnd => both(
                "a CDATA section's content cannot contain ']]>'",
                "CDATA 的內容不能包含 ']]>'",
            ),
            Self::WriteLt => both("write < as &lt;", "< 要寫成 &lt;"),
            Self::EmptyText => both(
                "text cannot be empty; delete it instead",
                "文字不能是空的；不要的話請刪除它",
            ),
            Self::BothQuotes => both(
                "an Attribute value cannot contain both ' and \", write one as &apos; or &quot;",
                "屬性的值不能同時包含 ' 和 \"，請把其中一種寫成 &apos; 或 &quot;",
            ),
            Self::NoSuchAttribute(a) => both(
                &format!("no such Attribute '{a}'"),
                &format!("沒有「{a}」這個屬性"),
            ),
            Self::AttributeExists(a) => both(
                &format!("Attribute '{a}' already exists on this Element"),
                &format!("這個元素已經有「{a}」屬性"),
            ),
            Self::AttributeHere(a) => both(
                &format!("'{a}' is already here; edit its value"),
                &format!("已經有「{a}」了；請直接編輯它的值"),
            ),
            Self::BadComment => both(
                "a comment cannot contain -- or end in -",
                "註解不能包含 --，也不能以 - 結尾",
            ),
            Self::OtherDeclaration => both(
                "EditDeclaration must keep the Node a Declaration of the same kind",
                "編輯後必須仍是同一種宣告",
            ),
            Self::OtherNodes => both(
                "this would add or remove other Nodes",
                "這會增加或減少其他節點",
            ),
            Self::ChangesAround => both(
                "in HTML this would end or change an Element around it or beside it",
                "在 HTML 裡，這會讓外層或旁邊的元素提早結束或改變",
            ),
            Self::EndsText(a) => both(
                &format!("this would end <{a}> too early"),
                &format!("這會讓 <{a}> 提早結束"),
            ),
            Self::OtherMarkdown => both(
                "in Markdown this would change another Node",
                "在 Markdown 裡，這會改變其他節點",
            ),
            Self::MoreThanText => both(
                "in Markdown this is more than a text; write \\ before a mark, or change it in the text view",
                "在 Markdown 裡，這樣寫不只是文字；請在符號前面加 \\，或在原始文字裡修改",
            ),
            Self::FixedTag => both(
                "a tag of Markdown cannot be renamed",
                "Markdown 的標籤不能改名",
            ),
            Self::FixedAttribute(a) => both(
                &format!("in Markdown, '{a}' cannot be changed this way"),
                &format!("在 Markdown 裡，「{a}」不能這樣改"),
            ),
            Self::NoNewAttribute => both(
                "Markdown has no place for this new Attribute, only for info on a code block and title on a link",
                "Markdown 沒有地方放這個新屬性，只能在程式碼區塊加 info、在連結加 title",
            ),
            Self::BadLevel => both(
                "the level of a heading is a number from 1 to 6",
                "標題的層級是 1 到 6 的數字",
            ),
            Self::LongHeading => both(
                "a heading over several lines can only have level 1 or 2",
                "寫成多行的標題只能是第 1 或第 2 級",
            ),
            Self::TrueOrFalse => both(
                "a task is completed or not: write true or false",
                "工作只有完成或未完成：請寫 true 或 false",
            ),
            Self::InDefinition => both(
                "this is written in the link definition; change it there",
                "這寫在連結定義裡；請到那裡修改",
            ),
            Self::NoMarkdownFormat => both(
                "Markdown is not formatted: its line breaks and spaces have a meaning",
                "Markdown 不能整理格式：它的換行和空格都有意義",
            ),
            Self::MarkdownWrap => both(
                "in Markdown, emph, strong and strikethrough go around text, block_quote around blocks, and nothing else",
                "在 Markdown 裡，只能用 emph、strong、strikethrough 包住文字，或用 block_quote 包住區塊",
            ),
            Self::MarkdownUnwrap => both(
                "in Markdown only emph, strong, strikethrough, link and block_quote can be unwrapped",
                "在 Markdown 裡，只有 emph、strong、strikethrough、link、block_quote 可以拆掉",
            ),
            Self::NeedsItem => both(
                "only items can stand in a list; begin it with a mark, as in - a",
                "清單裡只能放項目；開頭請加上符號，例如 - a",
            ),
            Self::TableShape => both(
                "in a table only whole rows below the header can be added, moved or deleted",
                "表格裡只能新增、移動或刪除標題列以下的整列",
            ),
            Self::EndsComment => both("this would end the comment too early", "這會讓註解提早結束"),
            Self::EmptyName => both("a name cannot be empty", "名稱不能是空的"),
            Self::BadName(a) => both(
                &format!("not a valid name: '{a}'"),
                &format!("「{a}」不能當名稱"),
            ),
            Self::DeleteRoot => both(
                "cannot delete the document's only root Element",
                "不能刪除文件唯一的根元素",
            ),
            Self::UnwrapLeaf => both(
                "only an Element can be unwrapped",
                "只有元素可以拆掉外層標籤",
            ),
            Self::UnwrapRoot => both(
                "cannot unwrap a top-level Node, the document needs exactly one root Element",
                "不能拆掉最上層的標籤，文件必須剛好有一個根元素",
            ),
            Self::RemarkRoot => both(
                "cannot remark the document's only root Element",
                "不能把文件唯一的根元素轉成註解",
            ),
            Self::RemarkComment => both(
                "this already holds a comment or --, so it cannot become a comment",
                "裡面已經有註解或 --，不能轉成註解",
            ),
            Self::NoMarkup => both("this comment holds no markup", "這個註解裡沒有標籤可以還原"),
            Self::AlreadyFirst => both(
                "already the first among its siblings",
                "已經是同一層的第一個",
            ),
            Self::AlreadyLast => both(
                "already the last among its siblings",
                "已經是同一層的最後一個",
            ),
            Self::MoveToItself => {
                both("cannot move a Node to itself", "不能把節點移到它自己的位置")
            }
            Self::MoveIntoItself => both(
                "cannot move a Node into itself or its own descendant",
                "不能把節點移到它自己裡面",
            ),
            Self::MoveRoot => both(
                "cannot move the document's only root Element",
                "不能移動文件唯一的根元素",
            ),
            Self::TextBesideRoot => both(
                "text cannot stand outside the root Element",
                "文字不能放在根元素外面",
            ),
            Self::OnlyMiscBesideRoot => both(
                "beside the root Element only comments and declarations can stand",
                "根元素旁邊只能放註解和宣告",
            ),
            Self::TextBesideText => both(
                "text here would join the text beside it; edit that text instead",
                "這裡的文字會和旁邊的文字連在一起；請直接編輯旁邊的文字",
            ),
            Self::JoinsTexts => both(
                "this would join two texts into one",
                "這會把兩段文字連成一段",
            ),
            Self::NothingInside(a) => both(
                &format!("nothing can go inside <{a}/>; it would have to be <{a}></{a}>"),
                &format!("<{a}/> 裡面不能放東西；要先寫成 <{a}></{a}>"),
            ),
            Self::AlwaysEmpty(a) => both(
                &format!("nothing can go inside <{a}>"),
                &format!("<{a}> 裡面不能放東西"),
            ),
            Self::InsideLeaf => both(
                "only an Element can hold other Nodes",
                "只有元素裡面可以放其他節點",
            ),
            Self::ClosesNothingHere(a) => both(
                &format!("{a} closes nothing here"),
                &format!("{a} 在這裡沒有對應的開始標籤"),
            ),
            Self::ExpectedName => both("expected a name", "這裡應該要有名稱"),
            Self::BeforeXmlDeclaration => both(
                "nothing can stand before the XML declaration, not even a space",
                "XML 宣告前面不能有任何東西，連空格也不行",
            ),
            Self::DoctypeCapitals => both("write <!DOCTYPE in capitals", "<!DOCTYPE 要用大寫"),
            Self::NoRoot => both("missing root element", "缺少根元素"),
            Self::ExpectedRoot => both("expected the root element", "這裡應該是根元素"),
            Self::AfterRoot => both("content after the root element", "根元素後面還有內容"),
            Self::ClosesNothing(a) => both(
                &format!("{a} closes nothing"),
                &format!("{a} 沒有對應的開始標籤"),
            ),
            Self::UnterminatedXmlDeclaration => {
                both("unterminated XML declaration", "XML 宣告沒有結尾")
            }
            Self::NoSpace => both(
                "missing whitespace before the next attribute",
                "下一個屬性前面缺少空格",
            ),
            Self::AttributeTwice(a) => both(
                &format!("attribute '{a}' appears more than once"),
                &format!("屬性「{a}」出現超過一次"),
            ),
            Self::ExpectedEquals => both("expected '=' in attribute", "屬性缺少 '='"),
            Self::UnterminatedValue => {
                both("unterminated attribute value", "屬性的值沒有結尾的引號")
            }
            Self::UnquotedValue => both("attribute value must be quoted", "屬性的值要加引號"),
            Self::BadCharacter => both("character not allowed in XML", "XML 不允許這個字元"),
            Self::BadReference => both(
                "character reference does not resolve to a legal XML character",
                "這個字元參照不是 XML 允許的字元",
            ),
            Self::WriteAmp => both("write & as &amp;", "& 要寫成 &amp;"),
            Self::WriteCdataEnd => both("write ]]> as ]]&gt;", "]]> 要寫成 ]]&gt;"),
            Self::UnterminatedComment => both("unterminated comment", "註解沒有結尾"),
            Self::ReservedTarget => both(
                "a PI target of 'xml' (any case) is reserved",
                "處理指令不能叫 'xml'（不分大小寫）",
            ),
            Self::UnterminatedPi => both("unterminated processing instruction", "處理指令沒有結尾"),
            Self::UnterminatedSubset => {
                both("unterminated internal DTD subset", "內部 DTD 沒有結尾")
            }
            Self::UnterminatedDoctype => {
                both("unterminated DOCTYPE declaration", "DOCTYPE 宣告沒有結尾")
            }
            Self::TooDeep(a) => both(
                &format!("more than {a} Elements inside each other"),
                &format!("元素超過 {a} 層"),
            ),
            Self::UnterminatedStartTag => both("unterminated start tag", "開始標籤沒有結尾"),
            Self::NoEndTag(a) => both(
                &format!("<{a}> has no end tag"),
                &format!("<{a}> 沒有結束標籤"),
            ),
            Self::ExpectedEndAtEof(a) => both(
                &format!("expected </{a}>, found the end of the text"),
                &format!("應該是 </{a}>，但文字已經結束"),
            ),
            Self::ExpectedEnd(a, b) => both(
                &format!("expected </{a}>, found </{b}>"),
                &format!("應該是 </{a}>，卻是 </{b}>"),
            ),
            Self::EndMatchesNothing(a) => both(
                &format!("end tag </{a}> does not match any open element"),
                &format!("結束標籤 </{a}> 沒有對應的開始標籤"),
            ),
            Self::UnterminatedEndTag => both("unterminated end tag", "結束標籤沒有結尾"),
            Self::UnterminatedCdata => both("unterminated CDATA section", "CDATA 沒有結尾"),
            Self::DuplicateId(a, nth, count) => both(
                &format!("the ID '{a}' is not unique ({nth} of {count})"),
                &format!("ID「{a}」重複了（第 {nth} 個，共 {count} 個）"),
            ),
            Self::TagCase(a, b) => both(
                &format!("<{a}> and </{b}> differ in upper and lower case"),
                &format!("<{a}> 和 </{b}> 的大小寫不一致"),
            ),
            Self::Deprecated(a) => both(
                &format!("<{a}> is no longer part of HTML"),
                &format!("<{a}> 已經不是 HTML 標準的標籤"),
            ),
            Self::NoAnchor(a) => both(
                &format!("this links to '#{a}', but nothing has that ID"),
                &format!("這個連結指向「#{a}」，但沒有元素是這個 ID"),
            ),
            Self::NoHeading(a) => both(
                &format!("this links to '#{a}', but no heading or ID has that name"),
                &format!("這個連結指向「#{a}」，但沒有標題或 ID 是這個名稱"),
            ),
            Self::HeadingSkips(a, before) => both(
                &format!("this heading of level {a} comes after one of level {before}"),
                &format!("這個標題是第 {a} 級，前一個是第 {before} 級，中間跳級了"),
            ),
            Self::NoFix => both(
                "there is no fix for this Problem",
                "這個問題沒有可以套用的修正",
            ),
            Self::OtherRoot(a, b) => both(
                &format!("the DOCTYPE says the root is <{a}>, not <{b}>"),
                &format!("DOCTYPE 說根元素是 <{a}>，不是 <{b}>"),
            ),
            Self::ElementNotDeclared(a) => both(
                &format!("<{a}> is not declared in the DTD"),
                &format!("DTD 沒有宣告 <{a}>"),
            ),
            Self::ElementNotAllowed(a, b, expected) => both(
                &match &expected[..] {
                    [] => format!("<{a}> is not allowed here in <{b}>"),
                    names => format!(
                        "<{a}> is not allowed here in <{b}>; expected {}",
                        tags(names, " or ")
                    ),
                },
                &match &expected[..] {
                    [] => format!("<{b}> 裡的這個位置不能放 <{a}>"),
                    names => format!(
                        "<{b}> 裡的這個位置不能放 <{a}>；應該是 {}",
                        tags(names, " 或 ")
                    ),
                },
            ),
            Self::ChildMissing(a, expected) => both(
                &match &expected[..] {
                    [] => format!("<{a}> is not complete"),
                    names => format!("<{a}> is not complete: {} is missing", tags(names, " or ")),
                },
                &match &expected[..] {
                    [] => format!("<{a}> 的內容不完整"),
                    names => format!("<{a}> 的內容不完整：缺少 {}", tags(names, " 或 ")),
                },
            ),
            Self::MustBeEmpty(a) => both(
                &format!("<{a}> must be empty"),
                &format!("<{a}> 裡面不能有任何東西"),
            ),
            Self::TextNotAllowed(a) => both(
                &format!("text is not allowed in <{a}>"),
                &format!("<{a}> 裡面不能直接放文字"),
            ),
            Self::AttributeNotDeclared(a, b) => both(
                &format!("the Attribute '{a}' is not declared for <{b}>"),
                &format!("DTD 沒有為 <{b}> 宣告「{a}」屬性"),
            ),
            Self::AttributeMissing(a, b) => both(
                &format!("<{b}> needs the Attribute '{a}'"),
                &format!("<{b}> 必須有「{a}」屬性"),
            ),
            Self::ValueNotInList(a, value, values) => both(
                &format!(
                    "'{a}' cannot be '{value}'; it can be {}",
                    listed(values, " or ")
                ),
                &format!(
                    "「{a}」不能是「{value}」；可以是 {}",
                    listed(values, " 或 ")
                ),
            ),
            Self::ValueFixed(a, value) => both(
                &format!("'{a}' must be '{value}'"),
                &format!("「{a}」必須是「{value}」"),
            ),
            Self::ValueNoName(a, value) => both(
                &format!("'{a}' cannot be '{value}': it has to be a name"),
                &format!("「{a}」不能是「{value}」：必須是合法的名稱"),
            ),
            Self::NoSuchId(a) => both(
                &format!("no Element has the ID '{a}'"),
                &format!("沒有元素的 ID 是「{a}」"),
            ),
            Self::DoctypeBroken => both(
                "not validated: the DOCTYPE is not understood",
                "沒有驗證：看不懂 DOCTYPE",
            ),
            Self::SubsetBroken(line) => both(
                &format!("not validated: the DTD in the document has an error on its line {line}"),
                &format!("沒有驗證：文件裡的 DTD 第 {line} 行有錯"),
            ),
            Self::DtdBroken(a, line) => both(
                &format!("not validated: the DTD has an error on line {line}: {a}"),
                &format!("沒有驗證：DTD 第 {line} 行有錯：{a}"),
            ),
            Self::DtdTooLarge => both("not validated: the DTD is too large", "沒有驗證：DTD 太大"),
            Self::DtdNotFetched(a) => both(
                &format!("not validated: tagy does not fetch a DTD from the network: {a}"),
                &format!("沒有驗證：tagy 不會從網路下載 DTD：{a}"),
            ),
            Self::DtdNotFound(a) => both(
                &format!("not validated: the DTD was not found: {a}"),
                &format!("沒有驗證：找不到 DTD：{a}"),
            ),
            Self::DtdUnreadable(a) => both(
                &format!("not validated: the DTD cannot be read: {a}"),
                &format!("沒有驗證：無法讀取 DTD：{a}"),
            ),
            Self::DtdNoFiles(a) => both(
                &format!("not validated: a web page cannot read the DTD beside the file: {a}"),
                &format!("沒有驗證：網頁讀不到檔案旁邊的 DTD：{a}"),
            ),
            Self::AtLine(line, reason) => {
                let reason = reason.text(language);
                both(
                    &format!("line {line}: {reason}"),
                    &format!("第 {line} 行：{reason}"),
                )
            }
            Self::Internal(text) => text.clone(),
        }
    }
}

fn tags(names: &[String], or: &str) -> String {
    let tags: Vec<_> = names.iter().map(|name| format!("<{name}>")).collect();
    listed(&tags, or)
}

fn listed(names: &[String], or: &str) -> String {
    match names {
        [first @ .., before, last] => {
            let first: String = first.iter().map(|name| format!("{name}, ")).collect();
            format!("{first}{before}{or}{last}")
        }
        names => names.concat(),
    }
}

/// In English.
impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text(Language::English))
    }
}

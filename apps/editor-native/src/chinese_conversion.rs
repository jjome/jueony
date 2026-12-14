//! Hangul 2024's 간체/번체 바꾸기 (Alt+Shift+F9, 편집 > 글자 바꾸기): the Chinese ideographs of a
//! body block become traditional (간체를 번체로) or simplified (번체를 간체로) one by one; other
//! characters stay. Jueony asks Windows (`LCMapStringEx` with `LCMAP_TRADITIONAL_CHINESE` or
//! `LCMAP_SIMPLIFIED_CHINESE`) and corrects it where Hangul differs. Measured on 12-14 through a
//! private Hangul (`ConvertJianFan` with `HConvertJianFan`'s `type`, 0 간체를 번체로 and 1 번체를
//! 간체로) over U+3007, Extension A, the URO and U+F900..U+FAFF:
//!
//! - Hangul changes 2,557 ideographs to traditional and 2,552 to simplified, one ideograph for one
//!   and nearly each pair both ways (后↔後, 发↔發); Windows agrees on 2,144 and 2,186 of them.
//! - Hangul also changes ideographs Windows leaves (于→於, 余→餘, 卜→蔔, 叁→三), prefers the
//!   forms used in Korea (为→爲, 历→曆, 钟→鍾, 汇→彙) and turns 樂·靈·臨 (KS X 1001's
//!   compatibility ideographs) into 乐·灵·临; it leaves some Windows changes (准, 台, 佈, 併, 係)
//!   and the 146 other compatibility ideographs Windows turns into their unified forms 번체를 간체로.
//! - Extension B and later, the radicals and the compatibility supplement stay as they are.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

const LCMAP_SIMPLIFIED_CHINESE: u32 = 0x0200_0000;
const LCMAP_TRADITIONAL_CHINESE: u32 = 0x0400_0000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LCMapStringEx(
        locale: *const u16, flags: u32, source: *const u16, source_len: i32, destination: *mut u16, destination_len: i32,
        version: *const std::ffi::c_void, reserved: *const std::ffi::c_void, sort_handle: isize,
    ) -> i32;
}

/// Ideographs Windows changes 간체를 번체로 and Hangul leaves.
const TRADITIONAL_KEEP: &str = concat!(
    "准凶刹台呐墒岩弑扞擀杆狸琅症眯睃睾肮芸苄苟蘖钜麽",
);

/// Each ideograph and what Hangul makes of it 간체를 번체로 where Windows differs.
const TRADITIONAL_PAIRS: &str = concat!(
    "丑醜丬爿为爲么麼于於云雲亸嚲伙夥余餘冢塚净淨凄淒凌淩凼氹刬剗勋勳勐猛勚勩卜蔔历曆叁三叆靉叇靆叹歎",
    "吁籲后後吣唚咔哢咝噝咤吒咴噅咸鹹哌呱唝嗊唡啢唣唕唿呼啮齧啰囉啴嘽嗬呵噼劈嚯謔圣聖坂阪垅壟垯墶垱壋",
    "垴堖埝墊埯垵塆壪塬原墙牆壸壼复複夸誇姜薑婳嫿尸屍屃屭岙嶴岳嶽峃嶨峣嶢崄嶮嵚嶔嵴脊幞襆干幹并並幺么",
    "庼廎彟彠御禦愍湣愿願慭憖憷怵懔懍扎紮扦扡挜掗挦撏捻撚揸摣斗鬥旸暘昽曨札劄杰傑枧梘柜櫃桊棬梼檮梾棶",
    "槚檟橥櫫檐簷汇彙污汙沓遝沨渢沵濔洼窪浉溮浐滻浕濜涂塗涌湧涢溳淀澱游遊溆漵溇漊滟灩滪澦漤濫潴瀦煅煆",
    "煳糊熘溜牦犛犟強犭犬犸獁狍麅狝獮猬蝟玙璵玚瑒玱瑲珉瑉珰璫琎璡璇璿畲佘疬鬁疴屙痖瘂瘆瘮癯臒眍瞘眬矓",
    "砜碸硁硜硅矽硙磑硚礄碹镟磙滾祎禕秾穠稆穭筑築筜簹箓籙糇餱纟糸纮紘纴紝纻紵纼紖绁絏绔絝绖絰绤綌绦絛",
    "绬緓绱緔绹綯缊縕缐線缞縗翙翽翚翬耢耮肷膁胨腖脏髒腌醃腘膕腭齶臜臢艳豔苘檾范範荙薘荬蕒荮葤莜蓧莼蓴",
    "萚蘀藁槁虬虯蝎蠍螀螿螨蟎蟏蠨袅嫋袆褘袯襏裈褌裥襇襁繈襕襴觃覎觍覥詟讋讠訁讱訒讻訩诇詗诐詖诪譸谞諝",
    "谥諡谫譾谷穀豮豶贠貟赍齎赑贔赒賙赗賵赟贇赪赬跖蹠跶躂轪軑轱軲轷軤辀輈辌輬辒轀郁鬱郄郤酦醱里裏鉅钜",
    "钎釺钑鈒钖鍚钘鈃钚鈈钟鍾钷鉕钻鑽铏鉶铓鋩铔錏铘鋣铚銍铞銱铦銛铻鋙锃鋥锈鏽锍鋶锎鐦锏鐧锘鍩锜錡锝鍀",
    "锠錩锧鑕锨鍁锪鍃锫錇锳鍈锽鍠锿鎄镃鎡镅鎇镈鎛镋钂镎鎿镕鎔镚鏰镠鏐镢钁镥鑥镩鑹镮鐶镲鑔镴鑞镵鑱闬閈",
    "闿闓阇闍阓闠阘闒阛闤陕陝霉黴鞒鞽鞴韝韨韍颋頲颎熲颒頮颕頴颙顒颣纇颥顬飏颺飐颭飔颸飖颻飗飀飚飆饤飣",
    "饦飥饳飿饸餄饹餎饻餏饾餖馀餘馂餕馃餜馇餷馉餶馌饁馎餺馓饊馕饢驲馹骃駰骉驫骍騂骎駸骔騌骕驌骙騤骦驦",
    "鱽魛鱾魢鲀魨鲄魺鲅鮁鲆鮃鲇鯰鲉鮋鲊鮓鲌鮊鲏鮍鲓鮳鲖鮦鲗鰂鲘鮜鲙鱠鲝鮺鲞鯗鲪鮶鲬鯒鲯鯕鲴鯝鲹鯵鲺鯴",
    "鲼鱝鲾鰏鲿鱨鳀鯷鳁鰮鳂鰃鳈鰁鳉鱂鳊鯿鳋鰠鳌鼇鳑鰟鳒鰜鳘鰵鳙鱅鳛鰼鳠鱯鳡鱤鳣鱣鸤鳲鸧鶬鸮鴞鸰鴒鸴鴬",
    "鸻鴴鸼鵃鹀鵐鹇鷳鹋鶓鹍鶤鹐鵮鹒鶊鹓鵷鹔鷫鹖鶡鹙鶖鹛鶥鹝鷊鹟鶲鹠鶹鹡鶺鹢鷁鹥鷖鹯鸇鹱鸌鹲鸏鹴鸘黡黶",
    "鼌鼂鼗鞀齄齇龁齕龂齗",
);

/// Ideographs Windows changes 번체를 간체로 and Hangul leaves.
const SIMPLIFIED_KEEP: &str = concat!(
    "伋伕佈佔佪併侷係倖倣偺傢僇僕僱儅儘儸兇冑凈剋剎剷劻勗勛勣勦匯卹吋吶呎唸啣喫嘆噁噹嚙嚥嚮囌墑墻壎妳",
    "姦姪嬝孃屝岧崙嵒巑巖庂廱弒弔彆彊彫彿復徬恆悽慄慇慼懞戉扐扠扢扺抃抆抎抴挶捍捨捲採揹搆搟撢擣攷旂晞",
    "暱暸朮杇枙枴桿榦槃槓樑檯櫺歷毌毬氾汍汎洩浬準溼滷潟濛瀰灕燄燐燬牪牴玆珮瑯瓖甦畬疿痠痲痳痺癥皻盪睏",
    "睪瞇瞭矇砲硃祅祇祐祕稜穫笻箄箇篠簑籐籤籥糢糰紲絃綵緻縚縯縳縴繫纍纔罈耑脣脧脩臟臺艣艷芐茍菴葯蔆蕓",
    "薧藷蘗衊衝衹裊裡製襬覈觔託訢註証誌謚譟讚貍跼踡踫輓迆迴迺週郃釐釦釬鉅鉆鉋銲銹錶鍊鎗鐉鐘鐽鑑鑤閒閤",
    "闆闢阨阯陜隄隻霑霤鞦韆颱颳飢餚餵餽骯髮鬆鬍鬚鬨鰲鶱鷴麵鼕齣更滑串句契金喇奈螺裸洛烙珞落酪卵拉廊朗",
    "浪狼冷老路露碌鹿弄牢磊雷漏累陋勒肋凌菱陵丹怒率北便不泌索塞省辰沈拾若掠略亮梁良量女旅黎力年列劣咽",
    "烈裂廉念捻令囹怜玲羚聆零例醴了僚寮尿料燎蓼阮柳流溜琉留硫六戮律栗率隆利吏履易李梨泥理痢罹里匿溺吝",
    "麟林淋立笠粒炙什茶刺切度拓糖宅洞暴行降廓兀晴益神祥福靖精羽逸都",
);

/// Each ideograph and what Hangul makes of it 번체를 간체로 where Windows differs.
const SIMPLIFIED_PAIRS: &str = concat!(
    "三叁么幺佘畲剗刬劄札劈噼勩勚勳勋原塬吒咤呱哌呵嗬呼唿哢咔唕唣唚吣啢唡嗊唝嘽啴噅咴噝咝嚲亸囉啰垵埯",
    "堖垴塚冢墊埝墶垯壋垱壟垅壪塆壼壸夥伙嫋袅嫿婳屍尸屙疴屭屃嶔嵚嶢峣嶨峃嶮崄嶴岙廎庼強犟彠彟後后怵憷",
    "憖慭懍懔扡扦掗挜摣揸撏挦於于暘旸曨昽梘枧棬桊棶梾槁藁檟槚檮梼檾苘櫫橥氹凼淩凌渢沨湣愍溜熘溮浉溳涢",
    "滻浐滾磙漊溇漵溆澦滪濔沵濜浕濫漤瀦潴灩滟煆煅熲颎爲为爿丬犛牦犬犭猛勐獁犸獮狝瑉珉瑒玚瑲玱璡琎璫珰",
    "璵玙璿璇瘂痖瘮瘆瞘眍矓眬矽硅硜硁碸砜磑硙礄硚禕祎穠秾穭稆簹筜籙箓糊煳糸纟紖纼紘纮紝纴紮扎紵纻絏绁",
    "絝绔絰绖絳绛綌绤綯绹緓绬緔绱線缐縕缊縗缞纇颣翬翚翽翙耮耢脊嵴腖胨膁肷膕腘臒癯臢臜葤荮蓧莜蓴莼蕒荬",
    "薘荙蘀萚虯虬蝟猬螿螀蟎螨蠍蝎蠨蟏褌裈褘袆襆幞襇裥襏袯襴襕覎觃覥觍訁讠訒讱訩讻詖诐詗诇諝谞諡谥譸诪",
    "譾谫讋詟豶豮貟贠賙赒賵赗贇赟贔赑赬赪躂跶軑轪軤轷軲轱輈辀輬辌轀辒遝沓郤郄鄕乡醱酦釺钎鈃钘鈈钚鈒钑",
    "鉕钷鉶铏銍铚銛铦銱铞鋙铻鋣铘鋥锃鋩铓鋶锍錇锫錏铔錡锜錩锠鍀锝鍁锨鍃锪鍈锳鍚钖鍠锽鍩锘鎄锿鎇镅鎔镕",
    "鎛镈鎡镃鎭镇鎿镎鏐镠鏰镚鐦锎鐧锏鐶镮鑔镲鑕锧鑞镴鑥镥鑱镵鑹镩钁镢钂镋钜鉅镟碹閈闬闍阇闒阘闓闿闠阓",
    "闤阛阪坂靆叇靉叆鞀鼗鞽鞒韍韨韝鞴頮颒頲颋頴颕顒颙顬颥颭飐颸飔颺飏颻飖飀飗飆飚飣饤飥饦飿饳餄饸餎饹",
    "餏饻餕馂餖饾餘馀餜馃餱糇餶馉餷馇餺馎饁馌饊馓饢馕馹驲駰骃駸骎騂骍騌骔騤骙驌骕驦骦驫骉鬁疬魛鱽魢鱾",
    "魨鲀魺鲄鮁鲅鮃鲆鮊鲌鮋鲉鮍鲏鮓鲊鮜鲘鮦鲖鮳鲓鮶鲪鮺鲝鯒鲬鯕鲯鯗鲞鯝鲴鯴鲺鯵鲹鯷鳀鯿鳊鰁鳈鰂鲗鰃鳂",
    "鰏鲾鰜鳒鰟鳑鰠鳋鰮鳁鰵鳘鰼鳛鱂鳉鱅鳙鱝鲼鱠鲙鱣鳣鱤鳡鱨鲿鱯鳠鳲鸤鴒鸰鴞鸮鴬鸴鴴鸻鵃鸼鵐鹀鵮鹐鵷鹓",
    "鶊鹒鶓鹋鶖鹙鶡鹖鶤鹍鶥鹛鶬鸧鶲鹟鶹鹠鶺鹡鷁鹢鷊鹝鷖鹥鷫鹔鸇鹯鸌鹱鸏鹲鸘鹴麅狍麼么黶黡鼂鼌齇齄齎赍",
    "齕龁齗龂齶腭樂乐靈灵臨临",
);

/// The ideographs 간체/번체 바꾸기 looks at; Hangul leaves everything else.
fn convertible(ch: char) -> bool {
    matches!(ch as u32, 0x3007 | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

/// Hangul's answers where Windows' differ: Some(new) or None to leave the ideograph.
fn corrections(traditional: bool) -> &'static HashMap<char, Option<char>> {
    static TABLES: [OnceLock<HashMap<char, Option<char>>>; 2] = [OnceLock::new(), OnceLock::new()];
    TABLES[usize::from(traditional)].get_or_init(|| {
        let (keep, pairs) = if traditional { (TRADITIONAL_KEEP, TRADITIONAL_PAIRS) } else { (SIMPLIFIED_KEEP, SIMPLIFIED_PAIRS) };
        let pairs: Vec<char> = pairs.chars().collect();
        keep.chars().map(|ch| (ch, None)).chain(pairs.chunks(2).map(|pair| (pair[0], Some(pair[1])))).collect()
    })
}

/// What Windows makes of one ideograph; None when it stays.
fn windows_map(ch: char, traditional: bool) -> Option<char> {
    let flags = if traditional { LCMAP_TRADITIONAL_CHINESE } else { LCMAP_SIMPLIFIED_CHINESE };
    let locale: Vec<u16> = "zh-CN\0".encode_utf16().collect();
    let mut source = [0u16; 2];
    let source = ch.encode_utf16(&mut source);
    let mut out = [0u16; 8];
    let written = unsafe {
        LCMapStringEx(
            locale.as_ptr(), flags, source.as_ptr(), source.len() as i32, out.as_mut_ptr(), out.len() as i32,
            std::ptr::null(), std::ptr::null(), 0,
        )
    };
    let written = usize::try_from(written).ok().filter(|&written| written > 0)?;
    let mut mapped = char::decode_utf16(out[..written].iter().copied());
    match (mapped.next(), mapped.next()) {
        (Some(Ok(new)), None) if new != ch => Some(new),
        _ => None,
    }
}

/// 간체를 번체로 (`traditional`) or 번체를 간체로 for one character; None when Hangul leaves it.
pub(crate) fn convert(ch: char, traditional: bool) -> Option<char> {
    if !convertible(ch) {
        return None;
    }
    match corrections(traditional).get(&ch) {
        Some(answer) => *answer,
        None => windows_map(ch, traditional),
    }
}

/// The replacements 간체/번체 바꾸기 makes in `text[bytes]`, one paragraph's part of the block.
pub(crate) fn plan(text: &str, bytes: Range<usize>, traditional: bool) -> Vec<(Range<usize>, String)> {
    let Some(block) = text.get(bytes.clone()) else { return Vec::new() };
    block.char_indices().filter_map(|(offset, ch)| {
        let at = bytes.start + offset;
        convert(ch, traditional).map(|new| (at..at + ch.len_utf8(), new.to_string()))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert_text(text: &str, traditional: bool) -> String {
        text.chars().map(|ch| convert(ch, traditional).unwrap_or(ch)).collect()
    }

    /// The samples measured in Hangul 2024 on 12-14.
    #[test]
    fn samples_match_hangul() {
        let sample = "abc 汉语 漢語 한글 \u{20000} 后 後 發 发 干 乾 幹 里 裏 面 麵";
        assert_eq!(convert_text(sample, true), "abc 漢語 漢語 한글 \u{20000} 後 後 發 發 幹 乾 幹 裏 裏 面 麵");
        assert_eq!(convert_text(sample, false), "abc 汉语 汉语 한글 \u{20000} 后 后 发 发 干 乾 干 里 里 面 麵");
        let forms = "为 爲 為 钟 鍾 鐘 后 後 樂 乐";
        assert_eq!(convert_text(forms, true), "爲 爲 為 鍾 鍾 鐘 後 後 樂 樂");
        assert_eq!(convert_text(forms, false), "为 为 为 钟 锺 鐘 后 后 乐 乐");
        // Only the block's part of the paragraph, and the UTF-8 length stays (all are BMP ideographs).
        assert_eq!(plan("汉语汉语", 3..9, true), [(3..6, "語".to_owned()), (6..9, "漢".to_owned())]);
        assert!(plan("한글 abc", 0..10, true).is_empty());
    }

    /// Every ideograph Hangul 2024 changed on 12-14 (each line: source and result pairs, 간체를
    /// 번체로 then 번체를 간체로), and none it left: Windows' answers with the corrections give
    /// Hangul's over all the ideographs measured.
    #[test]
    fn every_measured_ideograph_matches_hangul() {
        let fixture = include_str!("../tests/fixtures/chinese-conversion-hangul.txt");
        let lines: Vec<&str> = fixture.lines().collect();
        assert_eq!(lines.len(), 2);
        for (line, traditional) in lines.iter().zip([true, false]) {
            let pairs: Vec<char> = line.chars().collect();
            let hangul: HashMap<char, char> = pairs.chunks(2).map(|pair| (pair[0], pair[1])).collect();
            assert_eq!(hangul.len(), if traditional { 2557 } else { 2552 });
            let mut wrong = Vec::new();
            for code in (0x3007..=0x3007).chain(0x3400..=0x4DBF).chain(0x4E00..=0x9FFF).chain(0xF900..=0xFAFF) {
                let Some(ch) = char::from_u32(code) else { continue };
                if convert(ch, traditional) != hangul.get(&ch).copied() {
                    wrong.push(ch);
                }
            }
            assert!(wrong.is_empty(), "traditional {traditional}: {} differ, {:?}", wrong.len(), &wrong[..wrong.len().min(40)]);
        }
        // Outside those ranges Hangul changes nothing.
        for ch in ['\u{2F00}', '\u{3005}', '\u{20000}', '\u{2F800}', 'A', '가'] {
            assert_eq!((convert(ch, true), convert(ch, false)), (None, None), "{ch}");
        }
    }
}

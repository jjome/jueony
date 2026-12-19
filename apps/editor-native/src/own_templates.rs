//! Jueony's own starting documents for 문서 시작 도우미 and 문서마당, made when opened from the
//! lines below; nothing here comes from another program's templates.

use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText, TextPosition, TextRange};

pub(crate) struct OwnTemplate {
    pub(crate) name: &'static str,
    pub(crate) detail: &'static str,
    /// A line starting with `=` is centred, one starting with `>` goes to the right.
    lines: &'static [&'static str],
}

pub(crate) const OWN_TEMPLATES: [OwnTemplate; 6] = [
    OwnTemplate {
        name: "보고서", detail: "제목, 개요, 본문, 결론 순서의 보고서 틀입니다.",
        lines: &[
            "=보고서 제목", "", ">작성일:            ", ">작성자:            ", "", "1. 개요", "   보고하는 까닭과 범위를 두세 줄로 씁니다.", "",
            "2. 현황", "   ○ ", "   ○ ", "", "3. 문제점과 개선 방안", "   ○ ", "   ○ ", "", "4. 결론", "   ", "", "붙임  1. ",
        ],
    },
    OwnTemplate {
        name: "회의록", detail: "일시, 참석자, 안건과 결정 사항을 적는 틀입니다.",
        lines: &[
            "=회의록", "", "회의 이름: ", "일시: ", "장소: ", "참석자: ", "적은 사람: ", "", "안건", "1. ", "2. ", "", "나눈 이야기", "○ ", "○ ", "",
            "결정 사항", "○ ", "", "할 일 (담당자, 기한)", "○ ", "", "다음 회의: ",
        ],
    },
    OwnTemplate {
        name: "주간 업무 계획", detail: "요일별로 할 일을 적는 틀입니다.",
        lines: &[
            "=주간 업무 계획", "", ">기간:            ", ">이름:            ", "", "이번 주 목표", "○ ", "○ ", "", "월요일: ", "화요일: ", "수요일: ",
            "목요일: ", "금요일: ", "", "지난주에 넘어온 일", "○ ", "", "메모", "",
        ],
    },
    OwnTemplate {
        name: "편지", detail: "받는 사람, 인사, 본문, 맺음말이 있는 편지 틀입니다.",
        lines: &["받는 사람: ", "", "안녕하십니까.", "", "", "", "감사합니다.", "", ">날짜:            ", ">보내는 사람:            "],
    },
    OwnTemplate {
        name: "이력서", detail: "인적 사항, 학력, 경력, 자격을 적는 틀입니다.",
        lines: &[
            "=이력서", "", "이름: ", "연락처: ", "전자 우편: ", "주소: ", "", "학력", "○ ", "", "경력", "○ ", "○ ", "", "자격과 교육", "○ ", "",
            "위 내용은 사실과 같습니다.", "", ">            년      월      일", ">이름:            ",
        ],
    },
    OwnTemplate {
        name: "안내문", detail: "행사나 변경 사항을 알리는 글의 틀입니다.",
        lines: &["=안내 말씀", "", "", "1. 일시: ", "2. 장소: ", "3. 대상: ", "4. 내용: ", "", "문의: ", "", "=            년      월      일", "", "=보내는 곳"],
    },
];

/// The template as HWPX bytes.
pub(crate) fn document(template: &OwnTemplate) -> Result<Vec<u8>, DocumentError> {
    let mut editor = jueony_editor_native::open();
    let mut version = editor.create_document()?;
    let mut paragraph = Paragraph { section: 0, index: 0 };
    let mut previous = 0;
    let mut placed = Vec::new();
    for (index, line) in template.lines.iter().enumerate() {
        let (alignment, text) = match line.as_bytes().first() {
            Some(b'=') => (Some(ParagraphAlignment::Center), &line[1..]),
            Some(b'>') => (Some(ParagraphAlignment::Right), &line[1..]),
            _ => (None, *line),
        };
        if index != 0 {
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: previous })?;
            version = split.version;
            paragraph = split.caret.paragraph;
        }
        if !text.is_empty() {
            version = editor.replace_text(ReplaceText { version, range: TextRange { paragraph, bytes: 0..0 }, replacement: text })?;
        }
        previous = text.len();
        placed.extend(alignment.map(|alignment| (paragraph, alignment)));
    }
    for (paragraph, alignment) in placed {
        version = editor.set_paragraph_alignment(version, paragraph, alignment)?;
    }
    editor.encode_document(version, DocumentFormat::Hwpx)
}

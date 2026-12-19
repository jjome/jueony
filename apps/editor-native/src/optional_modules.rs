//! 추가 기능 설정 (도구 > 추가 기능 설정): Jueony's own parts that can be turned off. The commands of a part
//! that is off are greyed in the ribbon, the menus and the tool bars, and its keys do nothing.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::HWND;

use crate::document_menu::MenuCommand;
use crate::hangul_dialog::{Control, Decor, Kind, Layout, c};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};

pub(crate) struct Module {
    key: &'static str,
    pub(crate) name: &'static str,
    explains: &'static str,
    /// The starts of its commands' names.
    commands: &'static [&'static str],
}

const fn module(key: &'static str, name: &'static str, explains: &'static str, commands: &'static [&'static str]) -> Module {
    Module { key, name, explains, commands }
}

static MODULES: [Module; 11] = [
    module("assistant", "AI 도우미", "본문·표·스타일에 대한 AI 제안과 질문, AI 서비스 연결입니다. 끄면 AI 요청을 보내지 않습니다.",
        &["Model", "Agent", "ReadSelection", "ResumeReferenceSearch", "ConnectGemini", "ConnectChatGpt", "WorkspaceChat"]),
    module("work", "업무 관리", "업무 폴더와 문서 나무, 업무 서식, 검토 묶음입니다.",
        &["Workspaces", "WorkspaceNavigationPane", "BusinessTemplates", "ExportReviewBundle", "OpenReviewBundle", "ArchiveReviewBundle"]),
    module("spelling", "맞춤법 검사", "선택한 글의 맞춤법을 검사합니다.", &["SpellingCheck"]),
    module("translate", "번역", "고른 글, 문단이나 문서 전체를 다른 나라 말로 옮깁니다.", &["Translate"]),
    module("dictionary", "사전", "한자 사전, 낱말 사전, 한컴 사전과 유의어/반의어 사전 창입니다.",
        &["HanjaDictionary", "HancomDictionary", "Thesaurus", "WordDictionary", "PaneDictionary"]),
    module("mail-merge", "메일 머지", "자료 파일로 여러 사람의 문서를 만듭니다.", &["InsertMailMergeField", "MakeMailMerge"]),
    module("macro", "매크로", "키 매크로와 문서 매크로를 기록하고 실행합니다.",
        &["DefineKeyMacro", "RunKeyMacro", "StopKeyMacro", "MacroLibrary", "MacroReplace"]),
    module("presentation", "프레젠테이션", "문서를 전체 화면으로 한 쪽씩 보입니다.", &["RunPresentation", "Presentation"]),
    module("ole", "OLE 개체", "다른 프로그램의 개체를 넣고 그 프로그램에서 고칩니다.", &["InsertOleObject", "EditOleObject"]),
    module("recognition", "그림 글자 인식", "그림으로 된 PDF의 글자를 읽어 문서로 만듭니다.", &["ImportPdfOcrCopy"]),
    module("privacy", "개인 정보 보호", "문서에서 전화번호·전자 우편 따위를 찾아 가립니다.", &["Privacy"]),
];

thread_local! {
    /// The parts turned off, by place in [`MODULES`]; read once.
    static OFF: RefCell<Option<Vec<usize>>> = const { RefCell::new(None) };
}

fn off() -> Vec<usize> {
    if let Some(off) = OFF.with_borrow(Clone::clone) {
        return off;
    }
    let kept = crate::view_layout::value("modules-off").unwrap_or_default();
    let off: Vec<usize> = (0..MODULES.len()).filter(|index| kept.split(',').any(|key| key == MODULES[*index].key)).collect();
    OFF.set(Some(off.clone()));
    off
}

fn set_off(modules: Vec<usize>) {
    crate::view_layout::set_value("modules-off", &modules.iter().map(|index| MODULES[*index].key).collect::<Vec<_>>().join(","));
    OFF.set(Some(modules));
}

/// The part `command` belongs to when that part is off.
pub(crate) fn blocked_by(command: MenuCommand) -> Option<&'static Module> {
    let off = off();
    if off.is_empty() {
        return None;
    }
    let name = format!("{command:?}");
    off.into_iter().map(|index| &MODULES[index]).find(|module| module.commands.iter().any(|start| name.starts_with(start)))
}

pub(crate) fn allows(command: MenuCommand) -> bool {
    blocked_by(command).is_none()
}

const LIST: u16 = 4600;
const TOGGLE: u16 = 4601;
const NAME: u16 = 4602;
const EXPLAINS: u16 = 4603;
const ALL_ON: u16 = 4604;

const CONTROLS: &[Control] = &[
    c(SET, Kind::DefaultButton, [480, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [480, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 24, 420, 16], "Jueony의 추가 기능"),
    c(LIST, Kind::List, [32, 50, 220, 288], ""),
    c(NAME, Kind::Label, [270, 50, 180, 20], ""),
    c(EXPLAINS, Kind::Status, [270, 78, 180, 130], ""),
    c(TOGGLE, Kind::Button, [270, 220, 86, 28], "켜기/끄기"),
    c(ALL_ON, Kind::Button, [270, 310, 86, 28], "처음 값으로"),
];

static LAYOUT: Layout = Layout { width: 572, height: 364, controls: CONTROLS, decor: &[Decor::Frame([16, 11, 450, 342])] };

struct ModulesDialog {
    off: RefCell<Vec<usize>>,
    at: Cell<usize>,
}

impl ModulesDialog {
    fn show(&self, window: HWND) {
        let off = self.off.borrow();
        let rows: Vec<String> = MODULES.iter().enumerate()
            .map(|(index, module)| format!("{}  {}", if off.contains(&index) { "끔" } else { "켬" }, module.name)).collect();
        sd::fill_list(window, LIST, &rows, Some(self.at.get()));
        let module = &MODULES[self.at.get().min(MODULES.len() - 1)];
        sd::set_text(window, NAME, module.name);
        sd::set_text(window, EXPLAINS, module.explains);
    }
}

impl Dialog for ModulesDialog {
    fn start(&self, window: HWND) {
        self.show(window);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        match (id, code) {
            (SET, 0) => return Answer::Close(true),
            (LIST, 1) => {
                self.at.set(sd::list_selection(window, LIST).unwrap_or(0));
                self.show(window);
            }
            (TOGGLE, 0) | (LIST, 2) => {
                let at = sd::list_selection(window, LIST).unwrap_or_else(|| self.at.get());
                self.at.set(at);
                {
                    let mut off = self.off.borrow_mut();
                    match off.iter().position(|index| *index == at) {
                        Some(place) => { off.remove(place); }
                        None => off.push(at),
                    }
                }
                self.show(window);
            }
            (ALL_ON, 0) => {
                self.off.borrow_mut().clear();
                self.show(window);
            }
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows 추가 기능 설정; true when 설정 changed something.
pub(crate) fn show(owner: HWND) -> bool {
    let before = off();
    let dialog = ModulesDialog { off: RefCell::new(before.clone()), at: Cell::new(0) };
    if !sd::run(owner, "추가 기능 설정", &LAYOUT, &dialog) {
        return false;
    }
    let after = dialog.off.into_inner();
    let changed = after != before;
    set_off(after);
    changed
}

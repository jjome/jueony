use super::*;
use crate::agent_review::{AgentEditError, blank_table::BlankTableReview};

impl Preview {
    pub(crate) fn prepare_agent_blank_table(
        &self, captured: (DocumentVersion, TextPosition), dimensions: TableDimensions, width: Option<PageLength>,
    ) -> Result<BlankTableReview, AgentEditError> {
        if self.agent_body_insert_position()? != captured {
            return Err(AgentEditError::ChangedContext);
        }
        BlankTableReview::prepare(&self.editor, captured.0, captured.1, self.preferred_format(), dimensions, width)
    }

    pub(crate) fn check_agent_blank_table(&self, target: &BlankTableReview) -> Result<(), AgentEditError> {
        let (version, at) = self.agent_body_insert_position()?;
        target.check(&self.editor, version, at, self.preferred_format())
    }

    pub(crate) fn apply_agent_blank_table(&mut self, target: BlankTableReview) -> Result<bool, AgentEditError> {
        let (version, at) = self.agent_body_insert_position()?;
        let format = self.preferred_format();
        let version = target.apply(&mut self.editor, version, at, format)?;
        let table = self.editor.tables(version, at.paragraph).ok()
            .and_then(|tables| match tables.as_slice() { [table] => Some(*table), _ => None });
        if let Some(table) = table {
            let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            self.publish_cell_caret(version, CellTextPosition { paragraph, byte: 0 });
        } else {
            self.apply_edit(Ok(EditReceipt { version, caret: at }));
        }
        Ok(true)
    }
}

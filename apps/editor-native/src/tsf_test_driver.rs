use super::*;

/// A scripted text service calls the real COM sinks without a foreground input session.
pub(crate) struct ScriptedComposition {
    state: Rc<StoreState>,
    store: ITextStoreACP,
    composition: ITfContextOwnerCompositionSink,
}

impl TsfSession {
    pub(crate) fn scripted_composition(&self) -> Result<ScriptedComposition> {
        let state = Rc::clone(&self.state);
        let store: ITextStoreACP = ComStore { state: Rc::clone(&state) }.into();
        let composition = store.cast()?;
        Ok(ScriptedComposition { state, store, composition })
    }
}

impl ScriptedComposition {
    pub(crate) fn start(&self) -> Result<bool> {
        unsafe { self.composition.OnStartComposition(None::<&ITfCompositionView>) }.map(|started| started.as_bool())
    }

    pub(crate) fn set_text(&self, start: i32, end: i32, text: &str) -> Result<()> {
        let action = self.state.locks.borrow_mut().request(Access::ReadWrite, true, self.state.await_commit.get());
        if action != LockAction::Grant {
            return Err(Error::from_hresult(TS_E_SYNCHRONOUS));
        }
        // Emulate a granted write lock without replacing the installed service's advised sink.
        let text: Vec<_> = text.encode_utf16().collect();
        let change = unsafe { self.store.SetText(0, start, end, &text) };
        self.state.locks.borrow_mut().release();
        change?;
        unsafe { self.composition.OnUpdateComposition(None::<&ITfCompositionView>, None::<&ITfRange>) }
    }

    pub(crate) fn end(&self) -> Result<()> {
        unsafe { self.composition.OnEndComposition(None::<&ITfCompositionView>) }
    }
}

use super::*;

/// A scripted text service calls the real COM sinks without a foreground input session.
pub(crate) struct ScriptedComposition {
    state: Rc<StoreState>,
    store: ITextStoreACP,
    composition: ITfContextOwnerCompositionSink,
}

impl TsfSession {
    pub(crate) fn matches_published_text(&self, snapshot: TextSnapshot<'_>) -> bool {
        let projection = self.state.projection.borrow();
        projection.matches_target(snapshot.version, snapshot.paragraph)
            && projection.units(0, -1).is_ok_and(|units| units.iter().copied().eq(snapshot.text.encode_utf16()))
    }

    pub(crate) fn scripted_composition(&self) -> Result<ScriptedComposition> {
        let state = Rc::clone(&self.state);
        let store: ITextStoreACP = ComStore { state: Rc::clone(&state) }.into();
        let composition = store.cast()?;
        Ok(ScriptedComposition { state, store, composition })
    }
}

impl ScriptedComposition {
    pub(crate) fn with_write_lock(&self, exercise: impl FnOnce()) {
        self.begin_write_lock();
        exercise();
        self.end_write_lock();
    }

    pub(crate) fn begin_write_lock(&self) {
        assert_eq!(self.state.locks.borrow_mut().request(Access::ReadWrite, true, self.state.await_commit.get()),
            LockAction::Grant);
    }

    pub(crate) fn end_write_lock(&self) {
        self.state.locks.borrow_mut().release();
    }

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

impl ScriptedComposition {
    pub(crate) fn cancel_after_prior_write(
        &self, at: i32, text: &str, selected: std::ops::Range<i32>,
        preedit: &str, original: &str,
    ) -> Result<()> {
        let action = self.state.locks.borrow_mut().request(Access::ReadWrite, true, self.state.await_commit.get());
        if action != LockAction::Grant {
            return Err(Error::from_hresult(TS_E_SYNCHRONOUS));
        }
        // Model a TIP that batches an independent write and a composition in one lock.
        let result = (|| {
            let text: Vec<_> = text.encode_utf16().collect();
            unsafe {
                self.store.SetText(0, at, at, &text)?;
                self.store.SetSelection(&[TS_SELECTION_ACP {
                    acpStart: selected.start,
                    acpEnd: selected.end,
                    style: TS_SELECTIONSTYLE { ase: TS_AE_START, fInterimChar: BOOL(0) },
                }])?;
                assert!(self.composition.OnStartComposition(None::<&ITfCompositionView>)?.as_bool());
                let preedit: Vec<_> = preedit.encode_utf16().collect();
                self.store.SetText(0, selected.start, selected.end, &preedit)?;
                self.composition.OnUpdateComposition(None::<&ITfCompositionView>, None::<&ITfRange>)?;
                let original: Vec<_> = original.encode_utf16().collect();
                self.store.SetText(0, selected.start, selected.start + preedit.len() as i32, &original)?;
                self.composition.OnEndComposition(None::<&ITfCompositionView>)
            }
        })();
        self.state.locks.borrow_mut().release();
        result
    }
}

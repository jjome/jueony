//! Shared preflight and commit-time policy for workspace mutations.

/// The caller resolves paths against the existing Windows file boundary.
/// The binding must identify the resolved path, its parent chain and, for
/// an existing leaf, its file identity. An unresolved target is an error.
pub struct Endpoint<K> {
    pub binding: K,
    pub exists: bool,
    /// The protected leaf or nearest protected ancestor, if any.
    pub protected_by: Option<K>,
}

impl<K> Endpoint<K> {
    /// Apply a single lock snapshot to the resolved leaf and its ancestors.
    /// Supply scopes in leaf-to-root order to report the nearest lock.
    pub fn from_resolved(
        binding: K,
        exists: bool,
        scopes: impl IntoIterator<Item = K>,
        mut is_locked: impl FnMut(&K) -> bool,
    ) -> Self {
        Self { binding, exists, protected_by: scopes.into_iter().find(|scope| is_locked(scope)) }
    }
}

pub enum Operation<P> {
    Read,
    Change(P),
    CreateCopy(P),
    Move { source: P, destination: P },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Denial<K, E> {
    Unresolved(E),
    Protected(K),
    MissingSource,
    DestinationExists,
    ChangedTarget,
}

/// The token holds a target binding, not a reusable permission.
pub struct Prepared<P, K> {
    operation: Operation<P>,
    bindings: Vec<K>,
}

impl<P, K: Eq> Prepared<P, K> {
    pub fn prepare<E>(
        operation: Operation<P>,
        resolve: impl FnMut(&P) -> Result<Endpoint<K>, E>,
    ) -> Result<Self, Denial<K, E>> {
        let bindings = inspect(&operation, resolve)?;
        Ok(Self { operation, bindings })
    }

    /// Resolve from current policy and filesystem state immediately before
    /// the write. Hold the caller's file/policy guards through the write.
    pub fn recheck<E>(
        self,
        resolve: impl FnMut(&P) -> Result<Endpoint<K>, E>,
    ) -> Result<(), Denial<K, E>> {
        if inspect(&self.operation, resolve)? != self.bindings {
            return Err(Denial::ChangedTarget);
        }
        Ok(())
    }
}

fn inspect<P, K, E>(
    operation: &Operation<P>,
    mut resolve: impl FnMut(&P) -> Result<Endpoint<K>, E>,
) -> Result<Vec<K>, Denial<K, E>> {
    let mut check = |path: &P, must_exist| {
        let endpoint = resolve(path).map_err(Denial::Unresolved)?;
        if let Some(owner) = endpoint.protected_by {
            return Err(Denial::Protected(owner));
        }
        match (must_exist, endpoint.exists) {
            (true, false) => Err(Denial::MissingSource),
            (false, true) => Err(Denial::DestinationExists),
            _ => Ok(endpoint.binding),
        }
    };
    match operation {
        Operation::Read => Ok(Vec::new()),
        Operation::Change(target) => Ok(vec![check(target, true)?]),
        Operation::CreateCopy(destination) => Ok(vec![check(destination, false)?]),
        Operation::Move { source, destination } =>
            Ok(vec![check(source, true)?, check(destination, false)?]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(binding: u8, exists: bool, protected_by: Option<u8>) -> Result<Endpoint<u8>, ()> {
        Ok(Endpoint::from_resolved(binding, exists, [binding, 10], |scope| Some(*scope) == protected_by))
    }

    #[test]
    fn leaf_or_ancestor_locked_after_preparation_denies_change() {
        for owner in [20, 10] {
            let prepared = Prepared::prepare(Operation::Change("file"), |_| target(20, true, None)).unwrap();
            assert_eq!(prepared.recheck(|_| target(20, true, Some(owner))), Err(Denial::Protected(owner)));
            assert!(matches!(
                Prepared::prepare(Operation::Change("file"), |_| target(20, true, Some(owner))),
                Err(Denial::Protected(value)) if value == owner
            ));
        }
        let prepared = Prepared::prepare(Operation::Change("file"), |_| target(20, true, None)).unwrap();
        assert_eq!(prepared.recheck(|_| target(21, true, None)), Err(Denial::ChangedTarget));
    }

    #[test]
    fn read_and_new_copy_do_not_require_source_write_permission() {
        let read = Prepared::<&str, u8>::prepare::<()>(Operation::Read, |_| unreachable!()).unwrap();
        assert_eq!(read.recheck::<()>(|_| unreachable!()), Ok(()));
        let copy = || Prepared::prepare(Operation::CreateCopy("output"), |path| {
            assert_eq!(*path, "output");
            target(30, false, None)
        }).unwrap();
        assert_eq!(copy().recheck(|_| target(30, false, None)), Ok(()));
        assert_eq!(copy().recheck(|_| target(30, false, Some(10))), Err(Denial::Protected(10)));
        assert_eq!(copy().recheck(|_| target(30, true, None)), Err(Denial::DestinationExists));
    }

    #[test]
    fn move_checks_both_bindings_and_fails_closed_on_resolution_error() {
        let prepare = || Prepared::prepare(Operation::Move { source: "from", destination: "to" }, |path| {
            if *path == "from" { target(20, true, None) } else { target(30, false, None) }
        }).unwrap();
        assert_eq!(prepare().recheck(|path| {
            if *path == "from" { target(20, true, None) } else { target(30, false, Some(10)) }
        }), Err(Denial::Protected(10)));
        assert_eq!(prepare().recheck(|_| Err(())), Err(Denial::Unresolved(())));
    }
}

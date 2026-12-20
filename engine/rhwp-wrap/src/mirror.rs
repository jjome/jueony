//! Copies between the wrapper's public types and the engine's.

pub(crate) trait Mirror<T> {
    fn mirror(self) -> T;
}

macro_rules! same {
    ($($type:ty),*) => {
        $(impl Mirror<$type> for $type {
            fn mirror(self) -> $type {
                self
            }
        })*
    };
}

same!(bool, u8, i32, usize, f64, String, [u8; 3]);

impl<A: Mirror<B>, B> Mirror<Vec<B>> for Vec<A> {
    fn mirror(self) -> Vec<B> {
        self.into_iter().map(Mirror::mirror).collect()
    }
}

impl<A: Mirror<B>, B> Mirror<Option<B>> for Option<A> {
    fn mirror(self) -> Option<B> {
        self.map(Mirror::mirror)
    }
}

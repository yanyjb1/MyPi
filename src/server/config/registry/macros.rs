//! The declarative key macro: one line per key, one typed constant and one table row out.

macro_rules! keys {
    ($( $konst:ident : $ty:ty = $head:literal, $path:literal, $name:literal, $kind:ident, $default:expr, $comment:literal; )*) => {
        $( pub const $konst: TypedKey<$ty> = TypedKey::new(&Key {
            full: concat!($head, ".", $path, ".", $name),
            head: $head,
            path: $path,
            name: $name,
            kind: Kind::$kind,
            default: $default,
            comment: $comment,
        }); )*
        pub static KEYS: &[Key] = &[ $( Key {
            full: concat!($head, ".", $path, ".", $name),
            head: $head,
            path: $path,
            name: $name,
            kind: Kind::$kind,
            default: $default,
            comment: $comment,
        } ),* ];
    };
}

pub(crate) use keys;

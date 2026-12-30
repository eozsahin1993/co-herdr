//! How a file that sessions talk through becomes a type, and the type a file. Sessions of an older and of a newer Heel use the same
//! files at the same time, as during an update, so this holds for all of them:
//!
//! - What isn't known here, such as a field or a word of a newer Heel, is no mistake, and stays in the file as it is.
//! - What isn't there reads as nothing, and so does what is something else than it should be. It stays too, until it's changed.
//!
//! So a type may get more fields, and none may ever mean something else than before. `object!` and `words!` make such types.

use serde_json::{json, Value};

/// What a file can have at a place where something may be missing: one thing, a list, or a yes.
pub trait Kept: PartialEq + Sized {
    fn read(from: &Value) -> Self;

    /// This, given what is there now, which says something else.
    fn written(&self, old: &Value) -> Value;

    /// This, given what is there now. Only what has changed is written.
    fn over(&self, old: &Value) -> Value {
        if Self::read(old) == *self {
            old.clone()
        } else {
            self.written(old)
        }
    }
}

/// One thing of its kind. Only `read` can say that it isn't one.
pub trait One: PartialEq + Sized {
    fn read(from: &Value) -> Option<Self>;
    fn written(&self, old: &Value) -> Value;
}

impl<T: One> Kept for Option<T> {
    fn read(from: &Value) -> Self {
        T::read(from)
    }

    fn written(&self, old: &Value) -> Value {
        self.as_ref().map_or(Value::Null, |one| one.written(old))
    }
}

impl<T: One> Kept for Vec<T> {
    fn read(from: &Value) -> Self {
        from.as_array().into_iter().flatten().filter_map(T::read).collect()
    }

    /// One that was in the list before is still the same there, with all that isn't known of it.
    fn written(&self, old: &Value) -> Value {
        let mut before = old.as_array().cloned().unwrap_or_default();
        let mut same = |one: &T| Some(before.remove(before.iter().position(|old| T::read(old).as_ref() == Some(one))?));
        self.iter().map(|one| same(one).unwrap_or_else(|| one.written(&Value::Null))).collect()
    }
}

impl Kept for bool {
    fn read(from: &Value) -> Self {
        *from == true
    }

    fn written(&self, _: &Value) -> Value {
        json!(self)
    }
}

impl One for String {
    fn read(from: &Value) -> Option<Self> {
        from.as_str().map(str::to_owned)
    }

    fn written(&self, _: &Value) -> Value {
        json!(self)
    }
}

/// Such as a time, in seconds since 1970.
impl One for f64 {
    fn read(from: &Value) -> Option<Self> {
        from.as_f64()
    }

    fn written(&self, _: &Value) -> Value {
        json!(self)
    }
}

/// Such as the number of a process.
impl One for i64 {
    fn read(from: &Value) -> Option<Self> {
        from.as_i64()
    }

    fn written(&self, _: &Value) -> Value {
        json!(self)
    }
}

/// What a field is called in the file: as it is here. One that is a word of Rust itself has r# before it here.
pub fn called(field: &str) -> &str {
    field.trim_start_matches("r#")
}

/// An object, by its fields.
macro_rules! object {
    ($(#[$about:meta])* pub struct $name:ident { $($(#[$what:meta])* pub $field:ident: $kind:ty,)* }) => {
        $(#[$about])*
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            $($(#[$what])* pub $field: $kind,)*
        }

        impl $crate::shared::kept::One for $name {
            fn read(from: &serde_json::Value) -> Option<Self> {
                use $crate::shared::kept::Kept;
                from.is_object().then(|| $name { $($field: Kept::read(&from[$crate::shared::kept::called(stringify!($field))]),)* })
            }

            fn written(&self, old: &serde_json::Value) -> serde_json::Value {
                use $crate::shared::kept::Kept;
                let mut new = old.as_object().cloned().unwrap_or_default();
                $(
                    let old = new.get($crate::shared::kept::called(stringify!($field))).unwrap_or(&serde_json::Value::Null);
                    let value = self.$field.over(old);
                    if value != *old {
                        new.insert($crate::shared::kept::called(stringify!($field)).to_owned(), value);
                    }
                )*
                new.into()
            }
        }
    };
}

/// One of some words, or another one that a newer Heel knows.
macro_rules! words {
    ($(#[$about:meta])* pub enum $name:ident { $($(#[$what:meta])* $word:ident = $text:literal,)* }) => {
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq)]
        pub enum $name {
            $($(#[$what])* $word,)*
            Other(String),
        }

        impl $name {
            pub fn word(&self) -> &str {
                match self {
                    $($name::$word => $text,)*
                    $name::Other(word) => word,
                }
            }
        }

        impl $crate::shared::kept::One for $name {
            fn read(from: &serde_json::Value) -> Option<Self> {
                Some(match from.as_str()? {
                    $($text => $name::$word,)*
                    other => $name::Other(other.to_owned()),
                })
            }

            fn written(&self, _: &serde_json::Value) -> serde_json::Value {
                self.word().into()
            }
        }
    };
}

pub(crate) use {object, words};

#[cfg(test)]
mod tests {
    use super::*;

    words! {
        pub enum Color {
            Red = "red",
        }
    }
    object! {
        pub struct Ball {
            pub color: Option<Color>,
            pub size: Option<f64>,
            pub flat: bool,
            pub r#in: Option<String>,
        }
    }
    object! {
        pub struct Bag {
            pub name: Option<String>,
            pub first: Option<Ball>,
            pub balls: Vec<Ball>,
        }
    }

    fn changed(bag: Value, change: impl FnOnce(&mut Bag)) -> Value {
        let mut new: Option<Bag> = Kept::read(&bag);
        change(new.as_mut().unwrap());
        new.over(&bag)
    }

    #[test]
    fn what_is_odd_or_missing_reads_as_nothing() {
        for odd in
            [json!({}), json!({"name": 7, "first": "red", "balls": {}}), json!({"name": null, "first": [], "balls": [1, "a"]})]
        {
            assert_eq!(<Option<Bag>>::read(&odd), Some(Bag::default()), "{odd}");
        }
        assert_eq!(<Option<Bag>>::read(&json!("bag")), None);
        let ball = |ball| <Option<Ball>>::read(&ball).unwrap();
        assert_eq!(
            ball(json!({"color": "red", "size": 2})),
            Ball { color: Some(Color::Red), size: Some(2.0), ..Ball::default() }
        );
        assert_eq!(ball(json!({"color": "teal", "flat": "yes"})).color.unwrap().word(), "teal");
        assert_eq!(
            ball(json!({"in": "a bag", "flat": true})),
            Ball { r#in: Some("a bag".to_owned()), flat: true, ..Ball::default() }
        );
    }

    /// Whatever it is, to the last digit and in its order.
    #[test]
    fn what_is_not_changed_stays_as_it_is() {
        let bag =
            json!({"new": [1], "name": 7, "first": {"color": "teal", "weight": 3}, "size": 1773100800.1234567, "balls": "none"});
        assert_eq!(changed(bag.clone(), |_| ()).to_string(), bag.to_string());
        let named = changed(bag, |bag| bag.name = Some("a".to_owned()));
        let new = r#"{"new":[1],"name":"a","first":{"color":"teal","weight":3},"size":1773100800.1234567,"balls":"none"}"#;
        assert_eq!(named.to_string(), new);
    }

    #[test]
    fn a_change_leaves_what_it_does_not_know_of() {
        let bag = json!({"first": {"color": "teal", "weight": 3},
            "balls": [{"color": "red", "weight": 1}, {"size": 2, "weight": 2}, {"size": 2, "weight": 4}]});
        let new = changed(bag.clone(), |bag| {
            bag.first.as_mut().unwrap().size = Some(1.5);
            bag.balls.remove(0);
            bag.balls.push(Ball { flat: true, ..Ball::default() });
        });
        assert_eq!(
            new,
            json!({"first": {"color": "teal", "weight": 3, "size": 1.5},
                "balls": [{"size": 2, "weight": 2}, {"size": 2, "weight": 4}, {"flat": true}]})
        );
        assert_eq!(changed(bag, |bag| bag.first = None)["first"], Value::Null);
    }
}

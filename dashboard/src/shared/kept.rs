//! How a file that sessions talk through becomes a type, and the type a file. Sessions of an older and of a newer Heel use the same
//! files at the same time, as during an update, so this holds for all of them:
//!
//! - What isn't known here, such as a field or a word of a newer Heel, is no mistake, and stays in the file as it is.
//! - What isn't there reads as nothing, and so does what is something else than it should be. That goes with the next change of the
//!   object it's in.
//!
//! So a type may get more fields, and none may ever mean something else than before. `object!` and `words!` make such types.
//!
//! What stays goes with the object that it was read with, in `was`. So to change an object, change its fields. A new one in its
//! place, such as the next turn, has nothing of the one before.

use serde_json::{json, Map, Number, Value};

/// What a file can have at a place where something may be missing: one thing, a list, or a yes.
pub trait Kept: PartialEq + Sized {
    fn read(from: &Value) -> Self;
    fn written(&self) -> Value;
}

/// One thing of its kind. Only `read` can say that it isn't one.
pub trait One: PartialEq + Sized {
    fn read(from: &Value) -> Option<Self>;
    fn written(&self) -> Value;
}

/// An object as it was in the file, with what isn't known of it here. Empty for a new one.
pub type Was = Map<String, Value>;

impl<T: One> Kept for Option<T> {
    fn read(from: &Value) -> Self {
        T::read(from)
    }

    fn written(&self) -> Value {
        self.as_ref().map_or(Value::Null, One::written)
    }
}

impl<T: One> Kept for Vec<T> {
    fn read(from: &Value) -> Self {
        from.as_array().into_iter().flatten().filter_map(T::read).collect()
    }

    fn written(&self) -> Value {
        self.iter().map(One::written).collect()
    }
}

impl Kept for bool {
    fn read(from: &Value) -> Self {
        *from == true
    }

    fn written(&self) -> Value {
        json!(self)
    }
}

impl One for String {
    fn read(from: &Value) -> Option<Self> {
        from.as_str().map(str::to_owned)
    }

    fn written(&self) -> Value {
        json!(self)
    }
}

/// Such as a time, in seconds since 1970. A whole one is written as such, as jq does it.
impl One for f64 {
    fn read(from: &Value) -> Option<Self> {
        from.as_f64()
    }

    fn written(&self) -> Value {
        if self.fract() == 0.0 && self.abs() < 1e15 {
            json!(*self as i64)
        } else {
            json!(self)
        }
    }
}

/// Such as the number of a process. 2.0 is 2, as to jq.
impl One for i64 {
    fn read(from: &Value) -> Option<Self> {
        from.as_i64().or_else(|| from.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))
    }

    fn written(&self) -> Value {
        json!(self)
    }
}

/// One that stays as it was written: 12 doesn't become 12.0.
impl One for Number {
    fn read(from: &Value) -> Option<Self> {
        from.as_number().cloned()
    }

    fn written(&self) -> Value {
        Value::Number(self.clone())
    }
}

/// Whether that says nothing, whatever it's for.
pub fn nothing(value: &Value) -> bool {
    value.is_null() || *value == false || value.as_array().is_some_and(Vec::is_empty)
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
            /// How it was in the file: see kept.rs.
            pub was: $crate::shared::kept::Was,
        }

        impl $crate::shared::kept::One for $name {
            fn read(from: &serde_json::Value) -> Option<Self> {
                use $crate::shared::kept::{called, Kept};
                let was = from.as_object()?;
                Some($name { $($field: Kept::read(&from[called(stringify!($field))]),)* was: was.clone() })
            }

            /// As it was, but for the fields that have changed, and for those that couldn't be read: nobody could end what they say.
            fn written(&self) -> serde_json::Value {
                use $crate::shared::kept::{called, nothing, Kept};
                let (null, mut new) = (serde_json::Value::Null, self.was.clone());
                $(
                    let name = called(stringify!($field));
                    let old = new.get(name).unwrap_or(&null);
                    let odd = self.$field == <$kind as Kept>::read(&null) && !nothing(old);
                    if odd || self.$field != <$kind as Kept>::read(old) {
                        new.insert(name.to_owned(), Kept::written(&self.$field));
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

            fn written(&self) -> serde_json::Value {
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
        let mut new = <Bag as One>::read(&bag).unwrap();
        change(&mut new);
        One::written(&new)
    }

    #[test]
    fn what_is_odd_or_missing_reads_as_nothing() {
        for odd in
            [json!({}), json!({"name": 7, "first": "red", "balls": {}}), json!({"name": null, "first": [], "balls": [1, "a"]})]
        {
            let was = odd.as_object().unwrap().clone();
            assert_eq!(<Option<Bag>>::read(&odd), Some(Bag { was, ..Bag::default() }), "{odd}");
        }
        assert_eq!(<Option<Bag>>::read(&json!("bag")), None);
        let ball = |ball| <Option<Ball>>::read(&ball).unwrap();
        let red = ball(json!({"color": "red", "size": 2}));
        assert_eq!((red.color, red.size, red.flat, red.r#in), (Some(Color::Red), Some(2.0), false, None));
        assert_eq!(ball(json!({"color": "teal", "flat": "yes"})).color.unwrap().word(), "teal");
        let flat = ball(json!({"in": "a bag", "flat": true}));
        assert_eq!((flat.color, flat.size, flat.flat, flat.r#in.as_deref()), (None, None, true, Some("a bag")));
        let whole = [json!(2), json!(2.0), json!(2.5), json!("2")].map(|number| <Option<i64>>::read(&number));
        assert_eq!(whole, [Some(2), Some(2), None, None]);
    }

    /// Whatever it is, to the last digit and in its order.
    #[test]
    fn what_is_not_changed_stays_as_it_is() {
        let bag = json!({"new": [1], "name": false, "first": {"color": "teal", "weight": 3}, "size": 1773100800.1234567, "balls": null});
        assert_eq!(changed(bag.clone(), |_| ()).to_string(), bag.to_string());
        let named = changed(bag, |bag| bag.name = Some("a".to_owned()));
        let new = r#"{"new":[1],"name":"a","first":{"color":"teal","weight":3},"size":1773100800.1234567,"balls":null}"#;
        assert_eq!(named.to_string(), new);
    }

    /// As a script that hasn't moved can take it for a yes.
    #[test]
    fn what_cannot_be_read_goes_with_the_next_change() {
        let odd = json!({"name": true, "first": "red", "balls": {"a": 1}, "new": "odd"});
        assert_eq!(changed(odd, |_| ()), json!({"name": null, "first": null, "balls": [], "new": "odd"}));
        let odd = json!({"first": {"flat": "yes", "size": "big"}});
        let new = changed(odd, |bag| bag.first.as_mut().unwrap().size = Some(2.0));
        assert_eq!(new, json!({"first": {"flat": false, "size": 2}}));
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
        // Of two that look the same here, the other one goes. And one in a list keeps its own as it changes.
        let new = changed(bag.clone(), |bag| {
            bag.balls.remove(1);
            bag.balls[1].flat = true;
        });
        assert_eq!(new["balls"], json!([{"color": "red", "weight": 1}, {"size": 2, "weight": 4, "flat": true}]));
        assert_eq!(changed(bag, |bag| bag.first = None)["first"], Value::Null);
    }

    /// What was said of the one before isn't so of the next, whoever knows it.
    #[test]
    fn a_new_one_in_its_place_has_nothing_of_the_one_before() {
        let bag = json!({"name": "a", "first": {"color": "red", "weight": 3}, "new": 1});
        for color in [Color::Red, Color::Other("teal".to_owned())] {
            let new = Ball { color: Some(color.clone()), ..Ball::default() };
            let new = changed(bag.clone(), |bag| bag.first = Some(new));
            assert_eq!(new, json!({"name": "a", "first": {"color": color.word()}, "new": 1}));
        }
    }
}

use std::fmt;

use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

/// What a config looks like, without what is in it.
#[derive(Default)]
pub(super) enum Shape {
    /// A text, or anything else that holds nothing.
    #[default]
    Single,
    /// The shape of each item.
    List(Vec<Shape>),
    /// The shape of each setting, in the order they are in.
    Settings(Vec<Shape>),
}

impl<'de> Deserialize<'de> for Shape {
    /// Accepts everything that is YAML.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ReadingShape)
    }
}

struct ReadingShape;

impl<'de> Visitor<'de> for ReadingShape {
    type Value = Shape;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("anything")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_i128<E>(self, _: i128) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_u128<E>(self, _: u128) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_str<E>(self, _: &str) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_unit<E>(self) -> Result<Shape, E> {
        Ok(Shape::Single)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Shape, A::Error> {
        let mut shapes = Vec::new();
        while let Some(shape) = items.next_element()? {
            shapes.push(shape);
        }
        Ok(Shape::List(shapes))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut values: A) -> Result<Shape, A::Error> {
        let mut settings = Vec::new();
        // The name can be anything too, such as a list.
        while let Some((IgnoredAny, shape)) = values.next_entry()? {
            settings.push(shape);
        }
        Ok(Shape::Settings(settings))
    }
}

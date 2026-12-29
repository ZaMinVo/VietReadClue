//! Kiểu chung cho JSON của mô hình và file trao đổi.

use std::{fmt, marker::PhantomData};

use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};

macro_rules! wire_enum {
    ($name:ident: $($variant:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Deserialize, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum $name {
            $($variant),+
        }

        impl From<$name> for rc_contract::$name {
            fn from(value: $name) -> Self {
                match value {
                    $($name::$variant => Self::$variant),+
                }
            }
        }

        impl From<rc_contract::$name> for $name {
            fn from(value: rc_contract::$name) -> Self {
                match value {
                    $(rc_contract::$name::$variant => Self::$variant),+
                }
            }
        }
    };
}

wire_enum!(Level: NhanBiet, ThongHieu, VanDung);
wire_enum!(Kind: MainIdea, Detail, Inference, Vocabulary);

/// Kiểu struct của Serde mặc định nhận cả mảng. Khuôn của app chỉ nhận object.
#[derive(Serialize)]
#[serde(transparent)]
pub(crate) struct Object<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

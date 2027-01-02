//! How the values of a type lie in memory, as debug information says.

use std::collections::HashMap;

use gimli::{AttributeValue, constants as dw};

use super::entries::{At, Entries, Entry, Language, Member, number};
use crate::measured::native::types::{Field, Plain, Shape, Tree, Type, TypeId, Types};

/// The types asked for.
pub(super) struct Layouts<'a> {
    entries: &'a Entries<'a>,
    types: Types,
    known: HashMap<At, TypeId>,
}

impl<'a> Layouts<'a> {
    pub(super) fn new(entries: &'a Entries<'a>) -> Self {
        Self {
            entries,
            types: Types::default(),
            known: HashMap::new(),
        }
    }

    /// What a pointer of this type in C leads to. None if that is nothing in particular, which has no size.
    pub(super) fn led_to(&mut self, pointer: At) -> Option<TypeId> {
        let pointer = self.type_of(pointer);
        let Shape::Block(of) = self.types.get(pointer)?.shape else {
            return None;
        };
        (self.types.size(of) > 0).then_some(of)
    }

    pub(super) fn into_types(self) -> Types {
        self.types
    }

    /// Several types in a row.
    pub(super) fn all_of(&mut self, parts: &[TypeId]) -> TypeId {
        match parts {
            [one] => *one,
            _ => self.types.all_of(parts),
        }
    }

    pub(super) fn type_of(&mut self, at: At) -> TypeId {
        if let Some(known) = self.known.get(&at) {
            return *known;
        }
        // It is the same under another name, also while it is still being told.
        if let Some(of) = self.renamed(at) {
            let id = self.type_of(of);
            self.known.insert(at, id);
            return id;
        }
        let id = self.types.reserve();
        self.known.insert(at, id);
        if let Some(told) = self.new_type(at) {
            self.types.set(id, told);
        }
        id
    }

    /// What a type of C is another name for, or the same as but for who may change it.
    fn renamed(&self, at: At) -> Option<At> {
        let entry = self.entries.entry(at)?;
        let is_name = matches!(
            entry.tag(),
            dw::DW_TAG_typedef
                | dw::DW_TAG_const_type
                | dw::DW_TAG_volatile_type
                | dw::DW_TAG_restrict_type
                | dw::DW_TAG_atomic_type
        );
        if !is_name || self.entries.language(at.0) != Some(Language::C) {
            return None;
        }
        self.entries.named(at.0, &entry, dw::DW_AT_type)
    }

    fn new_type(&mut self, at: At) -> Option<Type> {
        let entry = self.entries.entry(at)?;
        let size = number(&entry, dw::DW_AT_byte_size);
        let of = self.entries.named(at.0, &entry, dw::DW_AT_type);
        let name = self
            .entries
            .text(at.0, &entry, dw::DW_AT_name)
            .unwrap_or_default();
        let told = |shape| {
            Some(Type {
                size: size.unwrap_or_default(),
                shape,
            })
        };
        let language = self.entries.language(at.0);
        let is_go = language == Some(Language::Go);
        // Where the entries of a map lie, a seed that differs decides.
        if is_go && name.starts_with("map[") {
            return Some(Type {
                size: 8,
                shape: Shape::Unreadable,
            });
        }
        match entry.tag() {
            dw::DW_TAG_pointer_type if is_go => {
                let shape = of.map_or(Shape::Address, |of| Shape::Pointer(self.type_of(of)));
                Some(Type { size: 8, shape })
            }
            dw::DW_TAG_subroutine_type if is_go => Some(Type {
                size: 8,
                shape: Shape::Address,
            }),
            dw::DW_TAG_base_type => told(Shape::Plain(plain(&entry, name, language))),
            dw::DW_TAG_enumeration_type => told(Shape::Plain(Plain::Choice)),
            dw::DW_TAG_typedef
            | dw::DW_TAG_const_type
            | dw::DW_TAG_volatile_type
            | dw::DW_TAG_restrict_type
            | dw::DW_TAG_atomic_type => {
                let of = self.type_of(of?);
                self.types.get(of).cloned()
            }
            dw::DW_TAG_pointer_type
            | dw::DW_TAG_reference_type
            | dw::DW_TAG_rvalue_reference_type => {
                let is_followed = entry.tag() != dw::DW_TAG_pointer_type
                    || name.starts_with('&')
                    || name.contains("Box<");
                let shape = match of {
                    Some(of) if is_followed => Shape::Reference(self.type_of(of)),
                    Some(of) if language == Some(Language::C) => Shape::Block(self.type_of(of)),
                    Some(_) | None => Shape::Address,
                };
                Some(Type { size: 8, shape })
            }
            dw::DW_TAG_array_type => self.array(at, of?),
            dw::DW_TAG_structure_type | dw::DW_TAG_class_type => {
                let shape = if language == Some(Language::C) {
                    self.class(at, name)
                } else {
                    self.structure(at, name)
                };
                told(shape.unwrap_or(Shape::Unreadable))
            }
            dw::DW_TAG_union_type if language == Some(Language::C) => {
                told(self.union(at).unwrap_or(Shape::Unreadable))
            }
            _ => told(Shape::Unreadable),
        }
    }

    fn array(&mut self, at: At, of: At) -> Option<Type> {
        let counts = self.entries.children(at);
        let counts = counts
            .iter()
            .filter(|entry| entry.tag() == dw::DW_TAG_subrange_type);
        let count = counts
            .map(|entry| {
                let last = || number(entry, dw::DW_AT_upper_bound)?.checked_add(1);
                number(entry, dw::DW_AT_count).or_else(last)
            })
            .try_fold(1_u64, |all, count| all.checked_mul(count?))?;
        let of = self.type_of(of);
        Some(Type {
            size: self.types.size(of).checked_mul(count)?,
            shape: Shape::Array { of, count },
        })
    }

    fn structure(&mut self, at: At, name: &str) -> Option<Shape> {
        let of = name.split('<').next().unwrap_or_default();
        match of {
            "String" | "&str" | "&mut str" => self.text(at),
            "Vec" => self.sequence(at, "pointer", "len", "T"),
            "VecDeque" => self.ring(at),
            "RawTable" => self.table(at),
            "BTreeMap" => self.tree(at),
            "Rc" | "Arc" => {
                let pointer = self.entries.find(at, "pointer")?.of;
                let inner =
                    self.entries
                        .named(pointer.0, &self.entries.entry(pointer)?, dw::DW_AT_type)?;
                Some(Shape::Reference(self.type_of(inner)))
            }
            // Two maps that hold the same hash it differently.
            "RandomState" => Some(Shape::Struct(Vec::new())),
            "RcInner" | "ArcInner" => Some(self.fields(at, &["strong", "weak"])),
            "RefCell" => Some(self.fields(at, &["borrow"])),
            _ => self.plain_structure(at),
        }
    }

    /// A struct of C, or a class of C++. Those of the standard library have parameters, and a program may
    /// well call something of its own the same.
    fn class(&mut self, at: At, name: &str) -> Option<Shape> {
        let Some((of, given)) = name.split_once('<') else {
            return self.plain_structure(at);
        };
        let known = match of {
            // It keeps eight in a byte.
            "vector" if given.starts_with("bool,") => return None,
            "vector" => self.vector(at),
            "basic_string" => self.sequence(at, "_M_p", "_M_string_length", "_CharT"),
            "basic_string_view" => self.sequence(at, "_M_str", "_M_len", "_CharT"),
            "unique_ptr" => self.only_pointer(at),
            "_Head_base" => self.part_of_tuple(at, given),
            _ => None,
        };
        known.or_else(|| self.plain_structure(at))
    }

    fn vector(&mut self, at: At) -> Option<Shape> {
        let start = self.entries.find(at, "_M_start")?;
        let of = self.entries.given(at, "_Tp")?;
        Some(Shape::Span {
            start: start.at,
            end: self.entries.find(at, "_M_finish")?.at,
            of: self.type_of(of),
        })
    }

    /// One that frees what it points to in the usual way is nothing but a pointer.
    fn only_pointer(&mut self, at: At) -> Option<Shape> {
        if number(&self.entries.entry(at)?, dw::DW_AT_byte_size) != Some(8) {
            return None;
        }
        let of = self.entries.given(at, "_Tp")?;
        let entry = self.entries.entry(of)?;
        let many = (entry.tag() == dw::DW_TAG_array_type)
            .then(|| self.entries.named(of.0, &entry, dw::DW_AT_type));
        Some(Shape::Block(self.type_of(many.flatten().unwrap_or(of))))
    }

    /// Goes by its place, which is the first thing that its type is given.
    fn part_of_tuple(&mut self, at: At, given: &str) -> Option<Shape> {
        let part = self.entries.find(at, "_M_head_impl")?;
        let digits = given.find(|it: char| !it.is_ascii_digit())?;
        let name = given.get(..digits)?.to_owned();
        Some(Shape::Struct(vec![Field {
            name,
            at: part.at,
            of: self.type_of(part.of),
        }]))
    }

    /// Bytes that go by several names are those of the largest part, if none has anything but numbers.
    fn union(&mut self, at: At) -> Option<Shape> {
        let members = self.entries.members(at);
        let fields: Vec<_> = members.iter().map(|member| self.field(member)).collect();
        let is_plain = |it: &Field| self.types.elements(it.of).is_some();
        if !fields.iter().all(is_plain) {
            return None;
        }
        let largest = fields
            .into_iter()
            .rev()
            .max_by_key(|it| self.types.size(it.of))?;
        Some(Shape::Struct(vec![largest]))
    }

    fn plain_structure(&mut self, at: At) -> Option<Shape> {
        let members = self.entries.members(at);
        let place = |name: &str| {
            let found = members.iter().find(|member| member.name == name);
            found.map(|member| (member.at, member.of))
        };
        // A slice, or a pointer to what is known only by its functions.
        if let (Some((pointer, to)), Some((length, _))) = (place("data_ptr"), place("length")) {
            let of = self
                .entries
                .named(to.0, &self.entries.entry(to)?, dw::DW_AT_type)?;
            let of = self.type_of(of);
            return Some(Shape::Sequence {
                pointer,
                length,
                of,
            });
        }
        if place("vtable").is_some() {
            return None;
        }
        if self.entries.language(at.0) == Some(Language::Go) {
            // An interface points to what is known only by its functions too.
            if place("data").is_some() && (place("tab").is_some() || place("_type").is_some()) {
                return None;
            }
            if let (Some((pointer, to)), Some((length, _))) =
                (place("array").or_else(|| place("str")), place("len"))
                && pointer == 0
                && let Some(of) = self.pointed_to(to)
            {
                let of = self.type_of(of);
                return Some(Shape::Sequence {
                    pointer,
                    length,
                    of,
                });
            }
        }
        let parts = self.entries.children(at);
        let mut parts = parts
            .iter()
            .filter(|entry| entry.tag() == dw::DW_TAG_variant_part);
        match parts.next() {
            Some(part) if members.is_empty() => self.variants((at.0, part.offset())),
            Some(_) => None,
            None => Some(self.fields(at, &[])),
        }
    }

    fn pointed_to(&self, pointer: At) -> Option<At> {
        let entry = self.entries.entry(pointer)?;
        self.entries.named(pointer.0, &entry, dw::DW_AT_type)
    }

    fn fields(&mut self, at: At, without: &[&str]) -> Shape {
        let members = self.entries.members(at);
        let kept = members
            .iter()
            .filter(|member| !without.contains(&member.name));
        let fields = kept.map(|member| self.field(member));
        Shape::Struct(fields.collect())
    }

    fn field(&mut self, member: &Member<'_>) -> Field {
        Field {
            name: member.name.to_owned(),
            at: member.at,
            of: self.type_of(member.of),
        }
    }

    fn variants(&mut self, part: At) -> Option<Shape> {
        let entry = self.entries.entry(part)?;
        let tag = self.entries.named(part.0, &entry, dw::DW_AT_discr);
        let (tag, tag_size) = match tag {
            Some(tag) => {
                let entry = self.entries.entry(tag)?;
                let of = self.entries.named(tag.0, &entry, dw::DW_AT_type)?;
                let of = self.type_of(of);
                let at = number(&entry, dw::DW_AT_data_member_location)?;
                (at, self.types.size(of))
            }
            None => (0, 0),
        };
        let mut variants = Vec::new();
        for variant in self.entries.children(part) {
            if variant.tag() != dw::DW_TAG_variant {
                continue;
            }
            let told = variant.attr(dw::DW_AT_discr_value);
            let told = match told {
                Some(told) => {
                    let signed = || Some(told.sdata_value()?.cast_unsigned());
                    let value = told.udata_value().or_else(signed)?;
                    let bits = u32::try_from(tag_size).ok()?.checked_mul(8)?;
                    let mask = u64::MAX.checked_shr(64_u32.checked_sub(bits)?);
                    Some(value & mask.unwrap_or_default())
                }
                None => None,
            };
            let members = self.entries.members((part.0, variant.offset()));
            let fields = members.iter().map(|member| self.field(member));
            variants.push((told, fields.collect()));
        }
        Some(Shape::Variants {
            tag,
            tag_size,
            variants,
        })
    }

    fn sequence(&mut self, at: At, pointer: &str, length: &str, of: &str) -> Option<Shape> {
        let of = self.entries.given(at, of)?;
        Some(Shape::Sequence {
            pointer: self.entries.find(at, pointer)?.at,
            length: self.entries.find(at, length)?.at,
            of: self.type_of(of),
        })
    }

    fn text(&mut self, at: At) -> Option<Shape> {
        let of = self.types.reserve();
        let shape = Shape::Plain(Plain::Letter);
        self.types.set(of, Type { size: 1, shape });
        let place = |names: [&str; 2]| {
            let mut names = names.into_iter();
            names.find_map(|name| self.entries.find(at, name))
        };
        Some(Shape::Sequence {
            pointer: place(["data_ptr", "pointer"])?.at,
            length: place(["length", "len"])?.at,
            of,
        })
    }

    fn ring(&mut self, at: At) -> Option<Shape> {
        let of = self.entries.given(at, "T")?;
        Some(Shape::Ring {
            pointer: self.entries.find(at, "pointer")?.at,
            length: self.entries.find(at, "len")?.at,
            head: self.entries.find(at, "head")?.at,
            capacity: self.entries.find(at, "cap")?.at,
            of: self.type_of(of),
        })
    }

    fn table(&mut self, at: At) -> Option<Shape> {
        let of = self.entries.given(at, "T")?;
        Some(Shape::Table {
            control: self.entries.find(at, "ctrl")?.at,
            mask: self.entries.find(at, "bucket_mask")?.at,
            of: self.type_of(of),
        })
    }

    fn tree(&mut self, at: At) -> Option<Shape> {
        let (key, value) = (self.entries.given(at, "K")?, self.entries.given(at, "V")?);
        let root = self.entries.find(at, "root")?;
        let within = |name| root.at.checked_add(self.entries.find(root.of, name)?.at);
        let (node, height) = (within("node")?, within("height")?);
        let pointer = self
            .entries
            .find(self.entries.find(root.of, "node")?.of, "pointer")?
            .of;
        let leaf = self
            .entries
            .named(pointer.0, &self.entries.entry(pointer)?, dw::DW_AT_type)?;
        let tree = Tree {
            node,
            height,
            length: self.entries.find(at, "length")?.at,
            count: self.entries.find(leaf, "len")?.at,
            keys: self.entries.find(leaf, "keys")?.at,
            values: self.entries.find(leaf, "vals")?.at,
            node_size: number(&self.entries.entry(leaf)?, dw::DW_AT_byte_size)?,
            key: self.type_of(key),
            value: self.type_of(value),
        };
        Some(Shape::Tree(Box::new(tree)))
    }
}

/// What a number is by how it is encoded.
fn plain(entry: &Entry<'_>, name: &str, language: Option<Language>) -> Plain {
    // `uint8_t` is another name for `unsigned char`, and a number.
    if name == "char" && language == Some(Language::C) {
        return Plain::Letter;
    }
    let Some(AttributeValue::Encoding(encoding)) = entry.attr_value(dw::DW_AT_encoding) else {
        return Plain::Choice;
    };
    match encoding {
        dw::DW_ATE_float => Plain::Float,
        dw::DW_ATE_signed | dw::DW_ATE_signed_char => Plain::Signed,
        dw::DW_ATE_unsigned | dw::DW_ATE_unsigned_char => Plain::Unsigned,
        dw::DW_ATE_boolean => Plain::Truth,
        _ => Plain::Choice,
    }
}

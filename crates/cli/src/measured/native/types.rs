//! How values lie in memory.

/// How far to follow what points to something that points on.
pub(super) const DEEPEST: usize = 24;

/// A type by its place among [`Types`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct TypeId(usize);

/// A part of a value: how far from its start it lies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub(super) name: String,
    pub(super) at: u64,
    pub(super) of: TypeId,
}

/// In the order in which the parts of a union count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Integer,
    Float,
}

/// What a number says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plain {
    Signed,
    Unsigned,
    Float,
    /// A byte of a text.
    Letter,
    /// One of two.
    Truth,
    /// Which of several it is, and not all numbers are one of them, as with a character.
    Choice,
}

impl Plain {
    pub(super) const fn kind(self) -> Kind {
        match self {
            Self::Float => Kind::Float,
            Self::Signed | Self::Unsigned | Self::Letter | Self::Truth | Self::Choice => {
                Kind::Integer
            }
        }
    }
}

/// What a value is made of. All distances are in bytes from the start of the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Plain(Plain),
    /// Where something is that there is no telling the length of.
    Address,
    /// Where some of a type are that there is no telling the number of.
    Block(TypeId),
    /// What it points to is what counts.
    Reference(TypeId),
    /// The same, or nothing where it is 0.
    Pointer(TypeId),
    /// As many of a type as `length` says, from where `pointer` points.
    Sequence {
        pointer: u64,
        length: u64,
        of: TypeId,
    },
    /// Those from where `start` points to where `end` does.
    Span {
        start: u64,
        end: u64,
        of: TypeId,
    },
    /// A sequence, which starts at `head` and goes on at the start once at the capacity.
    Ring {
        pointer: u64,
        length: u64,
        head: u64,
        capacity: u64,
        of: TypeId,
    },
    /// The hash table of Rust's standard library, in no order.
    Table {
        control: u64,
        mask: u64,
        of: TypeId,
    },
    Tree(Box<Tree>),
    Array {
        of: TypeId,
        count: u64,
    },
    Struct(Vec<Field>),
    /// One of several, told by a number.
    Variants {
        tag: u64,
        tag_size: u64,
        /// None for the one where the number is none of the others'.
        variants: Vec<(Option<u64>, Vec<Field>)>,
    },
    Unreadable,
}

/// The B-tree of Rust's standard library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tree {
    /// Where the map holds the root and its height, and how many entries there are.
    pub(super) node: u64,
    pub(super) height: u64,
    pub(super) length: u64,
    /// Where a node holds how many keys it has, the keys and the values.
    pub(super) count: u64,
    pub(super) keys: u64,
    pub(super) values: u64,
    pub(super) node_size: u64,
    pub(super) key: TypeId,
    pub(super) value: TypeId,
}

#[derive(Clone, Debug)]
pub(super) struct Type {
    pub(super) size: u64,
    pub(super) shape: Shape,
}

/// The types of a program that were asked for.
#[derive(Default)]
pub(super) struct Types(Vec<Type>);

/// A number within a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Scalar {
    pub(super) at: u64,
    pub(super) size: u64,
    pub(super) kind: Kind,
}

impl Types {
    /// A type that is still to be told, for those that hold themselves.
    pub(super) fn reserve(&mut self) -> TypeId {
        self.0.push(Type {
            size: 0,
            shape: Shape::Unreadable,
        });
        TypeId(self.0.len().saturating_sub(1))
    }

    pub(super) fn set(&mut self, id: TypeId, told: Type) {
        if let Some(held) = self.0.get_mut(id.0) {
            *held = told;
        }
    }

    /// One of several in a row, as a function returns them.
    pub(super) fn all_of(&mut self, parts: &[TypeId]) -> TypeId {
        let mut size = 0_u64;
        let mut fields = Vec::new();
        for part in parts {
            fields.push(Field {
                name: String::new(),
                at: size,
                of: *part,
            });
            size = size.saturating_add(self.size(*part).next_multiple_of(8));
        }
        let id = self.reserve();
        let shape = Shape::Struct(fields);
        self.set(id, Type { size, shape });
        id
    }

    pub(super) fn get(&self, id: TypeId) -> Option<&Type> {
        self.0.get(id.0)
    }

    pub(super) fn size(&self, id: TypeId) -> u64 {
        self.get(id).map_or(0, |it| it.size)
    }

    /// How many numbers each value of the type holds. None if that differs or cannot be told.
    pub(super) fn elements(&self, id: TypeId) -> Option<u64> {
        self.elements_within(id, DEEPEST)
    }

    fn elements_within(&self, id: TypeId, deep: usize) -> Option<u64> {
        let deep = deep.checked_sub(1)?;
        match &self.get(id)?.shape {
            Shape::Plain(_) => Some(1),
            Shape::Reference(to) => self.elements_within(*to, deep),
            Shape::Array { of, count } => self.elements_within(*of, deep)?.checked_mul(*count),
            Shape::Struct(fields) => {
                let mut fields = fields.iter();
                fields.try_fold(0_u64, |all, field| {
                    all.checked_add(self.elements_within(field.of, deep)?)
                })
            }
            Shape::Address
            | Shape::Block(_)
            | Shape::Pointer(_)
            | Shape::Sequence { .. }
            | Shape::Span { .. }
            | Shape::Ring { .. }
            | Shape::Table { .. }
            | Shape::Tree(_)
            | Shape::Variants { .. }
            | Shape::Unreadable => None,
        }
    }

    /// The numbers that a value is made of, unless there are many or they overlap.
    pub(super) fn scalars(&self, id: TypeId) -> Option<Vec<Scalar>> {
        let mut found = Vec::new();
        self.add_scalars(id, 0, &mut found)?;
        // One that is a float in some variants only is not taken for one.
        found.sort_unstable();
        found.dedup_by_key(|it| (it.at, it.size));
        let overlaps = found
            .iter()
            .zip(found.iter().skip(1))
            .any(|(one, next)| one.at.saturating_add(one.size) > next.at);
        (!overlaps).then_some(found)
    }

    fn add_scalars(&self, id: TypeId, from: u64, found: &mut Vec<Scalar>) -> Option<()> {
        if found.len() > 16 {
            return None;
        }
        let it = self.get(id)?;
        let mut push = |at: u64, size, kind| {
            let at = from.saturating_add(at);
            found.push(Scalar { at, size, kind });
        };
        match &it.shape {
            Shape::Plain(_) | Shape::Unreadable if it.size == 0 => {}
            Shape::Plain(plain) => push(0, it.size, plain.kind()),
            Shape::Address | Shape::Block(_) | Shape::Reference(_) | Shape::Pointer(_) => {
                push(0, it.size, Kind::Integer);
            }
            // With its capacity it has three.
            Shape::Sequence { .. } if it.size <= 24 => {
                (0..it.size)
                    .step_by(8)
                    .for_each(|at| push(at, 8, Kind::Integer));
            }
            Shape::Struct(fields) => self.add_fields(fields, from, found)?,
            Shape::Variants {
                tag,
                tag_size,
                variants,
            } => {
                push(*tag, *tag_size, Kind::Integer);
                for (_, fields) in variants {
                    self.add_fields(fields, from, found)?;
                }
            }
            Shape::Sequence { .. }
            | Shape::Span { .. }
            | Shape::Ring { .. }
            | Shape::Table { .. }
            | Shape::Tree(_)
            | Shape::Array { .. }
            | Shape::Unreadable => return None,
        }
        Some(())
    }

    fn add_fields(&self, fields: &[Field], from: u64, found: &mut Vec<Scalar>) -> Option<()> {
        fields
            .iter()
            .try_for_each(|it| self.add_scalars(it.of, from.saturating_add(it.at), found))
    }
}

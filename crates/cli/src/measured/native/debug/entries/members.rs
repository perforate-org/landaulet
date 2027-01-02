//! What the types in a program's debug information are made of.

use gimli::constants as dw;

use super::{At, Entries, Member, number};

impl<'a> Entries<'a> {
    pub(in crate::measured::native::debug) fn members(&self, at: At) -> Vec<Member<'a>> {
        let children = self.children(at);
        let children = children
            .iter()
            .filter(|entry| matches!(entry.tag(), dw::DW_TAG_member | dw::DW_TAG_inheritance));
        // Without a place it belongs to the type and not to each value.
        children
            .filter_map(|entry| {
                Some(Member {
                    name: self.text(at.0, entry, dw::DW_AT_name).unwrap_or_default(),
                    of: self.named(at.0, entry, dw::DW_AT_type)?,
                    at: number(entry, dw::DW_AT_data_member_location)?,
                })
            })
            .collect()
    }

    /// How far from its start a value has a member of the name, itself or in what it is made of.
    pub(in crate::measured::native::debug) fn find(
        &self,
        at: At,
        name: &str,
    ) -> Option<Member<'a>> {
        self.find_within(at, name, 8)
    }

    fn find_within(&self, at: At, name: &str, depth: u32) -> Option<Member<'a>> {
        let depth = depth.checked_sub(1)?;
        let mut members = self.members(at);
        for part in self.children(at) {
            if part.tag() == dw::DW_TAG_variant_part {
                for variant in self.children((at.0, part.offset())) {
                    members.extend(self.members((at.0, variant.offset())));
                }
            }
        }
        if let Some(found) = members.iter().position(|member| member.name == name) {
            return Some(members.swap_remove(found));
        }
        members.iter().find_map(|member| {
            let found = self.find_within(member.of, name, depth)?;
            let at = member.at.checked_add(found.at)?;
            Some(Member { at, ..found })
        })
    }

    /// What a type is given: the `T` of `Vec<T>`.
    pub(in crate::measured::native::debug) fn given(&self, at: At, name: &str) -> Option<At> {
        self.children(at).iter().find_map(|entry| {
            let is_it = entry.tag() == dw::DW_TAG_template_type_parameter
                && self.text(at.0, entry, dw::DW_AT_name) == Some(name);
            is_it.then(|| self.named(at.0, entry, dw::DW_AT_type))?
        })
    }
}

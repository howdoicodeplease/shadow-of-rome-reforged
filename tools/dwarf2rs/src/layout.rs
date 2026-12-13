//! Planning the field list of a `#[repr(C)]` type so that it reproduces a
//! given byte layout exactly.
//!
//! The input is the list of members with their original offsets. The plan
//! adds explicit padding for every gap (including the tail) and turns
//! members that share bytes into a union of alternatives. It fails rather
//! than produce a layout the Rust compiler would lay out differently.

/// One member as it will appear in Rust.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Byte offset in the original type.
    pub offset: u64,
    /// Size of the Rust type used for the member.
    pub size: u64,
    /// Alignment of the Rust type used for the member.
    pub align: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// `size` bytes of explicit padding at absolute `offset`.
    Pad { offset: u64, size: u64 },
    /// The member `items[index]`.
    Item { index: usize },
    /// Members that overlap, as a union whose alternatives all start at
    /// `offset`.
    Union {
        offset: u64,
        size: u64,
        align: u64,
        alts: Vec<Alt>,
    },
}

/// One alternative of an overlap region: members that follow each other
/// without overlapping. Slots are `Pad` or `Item`; offsets are absolute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alt {
    pub slots: Vec<Slot>,
    /// Size the alternative has in Rust (rounded up to `align`).
    pub size: u64,
    pub align: u64,
}

#[cfg(test)]
impl Alt {
    /// True if the alternative is one member starting at the region start,
    /// so it needs no wrapper struct.
    pub fn is_single_item(&self) -> bool {
        matches!(self.slots.as_slice(), [Slot::Item { .. }])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub slots: Vec<Slot>,
    /// Alignment the whole type has in Rust.
    pub align: u64,
}

fn round_up(value: u64, align: u64) -> u64 {
    value.div_ceil(align) * align
}

/// Plans a type of `total_size` bytes holding `items` (in declaration
/// order).
pub fn plan(items: &[Item], total_size: u64) -> Result<Plan, String> {
    for (index, item) in items.iter().enumerate() {
        if item.align == 0 || !item.align.is_power_of_two() {
            return Err(format!(
                "member #{index} has invalid alignment {}",
                item.align
            ));
        }
        if item.size % item.align != 0 {
            return Err(format!(
                "member #{index} has size {} that is not a multiple of its alignment {}",
                item.size, item.align
            ));
        }
        let fits = matches!(item.offset.checked_add(item.size), Some(end) if end <= total_size);
        if !fits {
            return Err(format!(
                "member #{index} at offset {} with size {} ends past the type size {total_size}",
                item.offset, item.size
            ));
        }
    }

    // Sweep by offset to find groups of members that share bytes. Zero-size
    // members sort first at their offset so they never start a group.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| (items[i].offset, items[i].size != 0, i));
    struct Group {
        start: u64,
        end: u64,
        members: Vec<usize>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for index in order {
        let item = &items[index];
        match groups.last_mut() {
            Some(group) if item.offset < group.end => {
                group.end = group.end.max(item.offset + item.size);
                group.members.push(index);
            }
            _ => groups.push(Group {
                start: item.offset,
                end: item.offset + item.size,
                members: vec![index],
            }),
        }
    }

    let mut slots = Vec::new();
    let mut cursor = 0u64;
    let mut type_align = 1u64;
    for mut group in groups {
        let (slot, size, align) = if let [index] = group.members[..] {
            (Slot::Item { index }, items[index].size, items[index].align)
        } else {
            group.members.sort_unstable();
            let alts = split_alternatives(items, &group.members, group.start)?;
            let align = alts.iter().map(|alt| alt.align).max().unwrap_or(1);
            let size = round_up(alts.iter().map(|alt| alt.size).max().unwrap_or(0), align);
            (
                Slot::Union {
                    offset: group.start,
                    size,
                    align,
                    alts,
                },
                size,
                align,
            )
        };
        if group.start < cursor {
            return Err(format!(
                "the overlapping members before offset {} need {} more byte(s) in Rust than the \
                 original layout leaves",
                group.start,
                cursor - group.start
            ));
        }
        if group.start % align != 0 {
            return Err(format!(
                "member at offset {} needs alignment {align} in Rust",
                group.start
            ));
        }
        if group.start > cursor {
            slots.push(Slot::Pad {
                offset: cursor,
                size: group.start - cursor,
            });
        }
        slots.push(slot);
        cursor = group.start + size;
        type_align = type_align.max(align);
    }
    if cursor > total_size {
        return Err(format!(
            "members need {cursor} bytes in Rust but the type is {total_size} bytes"
        ));
    }
    if cursor < total_size {
        slots.push(Slot::Pad {
            offset: cursor,
            size: total_size - cursor,
        });
    }
    if total_size % type_align != 0 {
        return Err(format!(
            "size {total_size} is not a multiple of the Rust alignment {type_align}"
        ));
    }
    Ok(Plan {
        slots,
        align: type_align,
    })
}

/// Splits overlapping members (ascending declaration order) into
/// alternatives. A member starts a new alternative when it begins before
/// the end of the previous member, which is how the flattened members of
/// anonymous unions appear in the debug data.
fn split_alternatives(items: &[Item], members: &[usize], start: u64) -> Result<Vec<Alt>, String> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut run_end = 0u64;
    for &index in members {
        let item = &items[index];
        match runs.last_mut() {
            Some(run) if item.offset >= run_end => run.push(index),
            _ => runs.push(vec![index]),
        }
        run_end = item.offset + item.size;
    }
    let mut alts = Vec::new();
    for run in runs {
        let mut slots = Vec::new();
        let mut cursor = start;
        let mut align = 1u64;
        for index in run {
            let item = &items[index];
            if (item.offset - start) % item.align != 0 {
                return Err(format!(
                    "member at offset {} in the overlap region starting at {start} needs \
                     alignment {} in Rust",
                    item.offset, item.align
                ));
            }
            if item.offset > cursor {
                slots.push(Slot::Pad {
                    offset: cursor,
                    size: item.offset - cursor,
                });
            }
            slots.push(Slot::Item { index });
            cursor = item.offset + item.size;
            align = align.max(item.align);
        }
        alts.push(Alt {
            slots,
            size: round_up(cursor - start, align),
            align,
        });
    }
    Ok(alts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(offset: u64, size: u64, align: u64) -> Item {
        Item {
            offset,
            size,
            align,
        }
    }

    fn pad(offset: u64, size: u64) -> Slot {
        Slot::Pad { offset, size }
    }

    fn it(index: usize) -> Slot {
        Slot::Item { index }
    }

    #[test]
    fn packed_members_need_no_padding() {
        let plan = plan(&[item(0, 4, 4), item(4, 2, 2), item(6, 2, 1)], 8).unwrap();
        assert_eq!(plan.slots, [it(0), it(1), it(2)]);
        assert_eq!(plan.align, 4);
    }

    #[test]
    fn gaps_and_tail_become_explicit_padding() {
        // CAMERA_HIT_DATA-like: u8, u8, [u8; 2] ... then a hole and a tail.
        let items = [item(0, 1, 1), item(4, 4, 4), item(8, 2, 2)];
        let plan = plan(&items, 16).unwrap();
        assert_eq!(plan.slots, [it(0), pad(1, 3), it(1), it(2), pad(10, 6)]);
    }

    #[test]
    fn empty_type_is_all_padding() {
        assert_eq!(plan(&[], 1).unwrap().slots, [pad(0, 1)]);
        assert_eq!(plan(&[], 0).unwrap().slots, []);
    }

    #[test]
    fn slots_follow_offsets_not_declaration_order() {
        let plan = plan(&[item(8, 4, 4), item(0, 4, 4)], 12).unwrap();
        assert_eq!(plan.slots, [it(1), pad(4, 4), it(0)]);
    }

    #[test]
    fn overlapping_members_become_a_union() {
        // DMA_TAG: { u16, u8, u8, u32 } | u64 | [u32; 2]
        let items = [
            item(0, 2, 2),
            item(2, 1, 1),
            item(3, 1, 1),
            item(4, 4, 4),
            item(0, 8, 8),
            item(0, 8, 4),
        ];
        let plan = plan(&items, 8).unwrap();
        let [Slot::Union {
            offset: 0,
            size: 8,
            align: 8,
            alts,
        }] = &plan.slots[..]
        else {
            panic!("expected one union, got {:?}", plan.slots);
        };
        assert_eq!(alts.len(), 3);
        assert_eq!(alts[0].slots, [it(0), it(1), it(2), it(3)]);
        assert!(!alts[0].is_single_item());
        assert_eq!((alts[0].size, alts[0].align), (8, 4));
        assert_eq!(alts[1].slots, [it(4)]);
        assert!(alts[1].is_single_item());
        assert_eq!(alts[2].slots, [it(5)]);
        assert_eq!(plan.align, 8);
    }

    #[test]
    fn union_region_inside_a_struct() {
        // SET_POS_INFO-like: region 2..8 between plain members.
        let items = [
            item(0, 1, 1), // set_no
            item(1, 1, 1), // info_no
            item(2, 6, 1), // free[6]
            item(2, 2, 2), // msg_no
            item(4, 1, 1), // sub_type
            item(7, 1, 1), // remark (after a hole at 5..7)
            item(8, 4, 4),
        ];
        let plan = plan(&items, 12).unwrap();
        assert_eq!(plan.slots.len(), 4);
        assert_eq!(plan.slots[0], it(0));
        assert_eq!(plan.slots[1], it(1));
        let Slot::Union {
            offset: 2,
            size: 6,
            align: 2,
            alts,
        } = &plan.slots[2]
        else {
            panic!("expected a union, got {:?}", plan.slots[2]);
        };
        assert_eq!(alts[0].slots, [it(2)]);
        assert_eq!(alts[1].slots, [it(3), it(4), pad(5, 2), it(5)]);
        assert_eq!(alts[1].size, 6);
        assert_eq!(plan.slots[3], it(6));
    }

    #[test]
    fn alternative_not_starting_at_region_start_gets_leading_padding() {
        // u32 at 0 overlapping a u16 at 2.
        let plan = plan(&[item(0, 4, 4), item(2, 2, 2)], 4).unwrap();
        let [Slot::Union { alts, .. }] = &plan.slots[..] else {
            panic!("expected a union")
        };
        assert_eq!(alts[1].slots, [pad(0, 2), it(1)]);
        assert!(!alts[1].is_single_item());
    }

    #[test]
    fn zero_size_members_do_not_form_unions() {
        let plan = plan(&[item(0, 4, 4), item(0, 0, 1), item(4, 0, 4)], 4).unwrap();
        assert_eq!(plan.slots, [it(1), it(0), it(2)]);
    }

    #[test]
    fn misaligned_member_is_rejected() {
        let err = plan(&[item(0, 1, 1), item(2, 4, 4)], 8).unwrap_err();
        assert!(err.contains("alignment 4"), "{err}");
    }

    #[test]
    fn size_not_multiple_of_alignment_is_rejected() {
        let err = plan(&[item(0, 8, 8), item(8, 4, 4)], 12).unwrap_err();
        assert!(err.contains("not a multiple"), "{err}");
    }

    #[test]
    fn member_past_the_end_is_rejected() {
        let err = plan(&[item(4, 8, 4)], 8).unwrap_err();
        assert!(err.contains("ends past"), "{err}");
    }

    #[test]
    fn union_that_rust_would_grow_is_rejected() {
        // { u32, u8 } is 8 bytes in Rust, but the next member sits at 5.
        let items = [item(0, 4, 4), item(4, 1, 1), item(0, 5, 1), item(5, 1, 1)];
        let err = plan(&items, 8).unwrap_err();
        assert!(err.contains("more byte(s)"), "{err}");
    }

    #[test]
    fn plan_covers_every_byte_exactly_once() {
        let items = [
            item(0, 1, 1),
            item(8, 8, 8),
            item(8, 4, 4),
            item(12, 4, 4),
            item(20, 2, 2),
        ];
        let plan = plan(&items, 24).unwrap();
        let mut cursor = 0;
        for slot in &plan.slots {
            let (offset, size) = match slot {
                Slot::Pad { offset, size } | Slot::Union { offset, size, .. } => (*offset, *size),
                Slot::Item { index } => (items[*index].offset, items[*index].size),
            };
            assert_eq!(offset, cursor);
            cursor += size;
        }
        assert_eq!(cursor, 24);
    }
}

use crate::core::utils::*;
use crate::core::value::*;

/// The values of an environment, by pointer.
///
/// A pointer holds the position of its value and the generation of that
/// position. The generation goes up when the value is collected, so a pointer
/// that outlived its value finds nothing, even after another value takes the
/// position.
///
/// Values are created with `FireEnv::create_heap_value`, which counts them for
/// the garbage collector.
#[derive(Debug, Default)]
pub struct FireHeap {
    slots: Vec<FireHeapSlot>,
    /// The empty positions that can be used again.
    free: Vec<u32>,
    len: usize,
}

#[derive(Debug)]
struct FireHeapSlot {
    /// The generation of the value here or, in an empty slot, of the next one.
    generation: u32,
    value: Option<FireColouredValue>,
}

impl FireHeap {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many values there are.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, ptr: FireHeapPtr) -> Option<&FireColouredValue> {
        match self.slots.get(ptr.position() as usize) {
            Some(slot) if slot.generation == ptr.generation() => slot.value.as_ref(),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, ptr: FireHeapPtr) -> Option<&mut FireColouredValue> {
        match self.slots.get_mut(ptr.position() as usize) {
            Some(slot) if slot.generation == ptr.generation() => slot.value.as_mut(),
            _ => None,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (FireHeapPtr, &FireColouredValue)> {
        (0u32..).zip(&self.slots).filter_map(|(position, slot)| {
            slot.value
                .as_ref()
                .map(|value| (FireHeapPtr::new(position, slot.generation), value))
        })
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (FireHeapPtr, &mut FireColouredValue)> {
        (0u32..)
            .zip(&mut self.slots)
            .filter_map(|(position, slot)| {
                let ptr = FireHeapPtr::new(position, slot.generation);
                slot.value.as_mut().map(|value| (ptr, value))
            })
    }

    /// Removes the values for which `keep` returns false.
    pub fn retain(&mut self, mut keep: impl FnMut(FireHeapPtr, &mut FireColouredValue) -> bool) {
        for (position, slot) in (0u32..).zip(&mut self.slots) {
            let ptr = FireHeapPtr::new(position, slot.generation);

            let is_kept = match &mut slot.value {
                Some(value) => keep(ptr, value),
                None => continue,
            };

            if is_kept {
                continue;
            }

            slot.value = None;
            self.len -= 1;

            // After the last generation the position is never used again: the
            // first one would bring old pointers back to life.
            if let Some(next) = slot.generation.checked_add(1) {
                slot.generation = next;
                self.free.push(position);
            }
        }
    }

    pub(crate) fn insert(&mut self, value: FireColouredValue) -> FireHeapPtr {
        self.len += 1;

        if let Some(position) = self.free.pop() {
            let slot = &mut self.slots[position as usize];
            slot.value = Some(value);
            return FireHeapPtr::new(position, slot.generation);
        }

        let position = u32::try_from(self.slots.len()).expect("the heap has a free position");
        self.slots.push(FireHeapSlot {
            generation: 0,
            value: Some(value),
        });
        FireHeapPtr::new(position, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cell::*;
    use crate::core::colour::*;

    fn int(value: isize) -> FireColouredValue {
        FireColoured::new(FireValue::Cell(FireCell::Int(value)))
    }

    #[test]
    fn a_pointer_holds_a_position_and_a_generation() {
        let ptr = FireHeapPtr::new(7, 3);
        assert_eq!(ptr, FireHeapPtr(3 << 32 | 7));
        assert_eq!((ptr.position(), ptr.generation()), (7, 3));

        let last = FireHeapPtr::new(u32::MAX, u32::MAX);
        assert_eq!(last, FireHeapPtr(u64::MAX));
    }

    #[test]
    fn an_old_pointer_does_not_find_the_new_value() {
        let mut heap = FireHeap::new();
        let old = heap.insert(int(1));
        heap.retain(|_, _| false);
        assert!(heap.is_empty());

        let new = heap.insert(int(2));
        assert_eq!(new.position(), old.position());
        assert_ne!(new, old);
        assert!(heap.get(old).is_none());
        assert!(heap.get_mut(old).is_none());
        assert!(heap.get(new).is_some());
        assert_eq!(heap.len(), 1);
    }

    #[test]
    fn a_position_retires_after_its_last_generation() {
        let mut heap = FireHeap::new();
        let first = heap.insert(int(1));
        heap.slots[0].generation = u32::MAX;
        let last = FireHeapPtr::new(0, u32::MAX);
        assert!(heap.get(last).is_some());

        heap.retain(|_, _| false);
        let next = heap.insert(int(2));
        assert_eq!(next.position(), 1);
        assert!(heap.get(first).is_none());
        assert!(heap.get(last).is_none());
        assert_eq!(heap.len(), 1);

        // Nor does a later collection bring it back.
        heap.retain(|_, _| false);
        assert_eq!(heap.free, [1]);
    }

    #[test]
    fn iterates_and_retains_only_the_values_there_are() {
        let mut heap = FireHeap::new();
        let ptrs: Vec<_> = (0..6).map(|value| heap.insert(int(value))).collect();
        heap.retain(|ptr, _| ptr.position() % 2 == 0);
        let kept = [ptrs[0], ptrs[2], ptrs[4]];
        assert_eq!(heap.len(), 3);
        assert!(heap.iter().map(|(ptr, _)| ptr).eq(kept));
        assert!(heap.iter_mut().map(|(ptr, _)| ptr).eq(kept));

        let mut seen = 0;
        heap.retain(|_, _| {
            seen += 1;
            true
        });
        assert_eq!(seen, 3);
    }
}

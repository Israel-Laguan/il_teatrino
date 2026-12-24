//! Accessor values in memory, without buffer views, strides or sparse storage.
use crate::Result;

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    I8(Vec<i8>),
    U8(Vec<u8>),
    I16(Vec<i16>),
    U16(Vec<u16>),
    U32(Vec<u32>),
    F32(Vec<f32>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Array {
    pub data: Data,
    /// Components per element.
    pub width: usize,
    pub normalized: bool,
}

/// Runs one expression for whichever component type the data has.
macro_rules! each {
    ($data:expr, $values:ident => $body:expr) => {
        match $data {
            Data::I8($values) => $body,
            Data::U8($values) => $body,
            Data::I16($values) => $body,
            Data::U16($values) => $body,
            Data::U32($values) => $body,
            Data::F32($values) => $body,
        }
    };
}

impl Array {
    pub fn floats(width: usize, values: Vec<f32>) -> Self {
        Self { data: Data::F32(values), width, normalized: false }
    }

    /// Read `count` elements that start `stride` bytes apart.
    pub fn read(bytes: &[u8], stride: usize, count: usize, width: usize, component: u64) -> Result<Self> {
        let size = component_size(component)?;
        if stride < size * width {
            return Err("a buffer view has a stride smaller than its elements".into());
        }
        let end = count.checked_sub(1).map_or(Some(0), |last| last.checked_mul(stride)?.checked_add(size * width));
        if end.is_none_or(|end| end > bytes.len()) {
            return Err("an accessor reaches past the end of its buffer view".into());
        }
        let at = |i: usize| &bytes[(i / width) * stride + (i % width) * size..][..size];
        let n = count * width;
        macro_rules! values {
            ($ty:ty) => {
                (0..n).map(|i| <$ty>::from_le_bytes(at(i).try_into().unwrap())).collect()
            };
        }
        let data = match component {
            5120 => Data::I8(values!(i8)),
            5121 => Data::U8(values!(u8)),
            5122 => Data::I16(values!(i16)),
            5123 => Data::U16(values!(u16)),
            5125 => Data::U32(values!(u32)),
            _ => Data::F32(values!(f32)),
        };
        Ok(Self { data, width, normalized: false })
    }

    pub fn len(&self) -> usize {
        each!(&self.data, v => v.len()) / self.width
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn component(&self) -> u64 {
        match self.data {
            Data::I8(_) => 5120,
            Data::U8(_) => 5121,
            Data::I16(_) => 5122,
            Data::U16(_) => 5123,
            Data::U32(_) => 5125,
            Data::F32(_) => 5126,
        }
    }

    /// One component as the number it stands for.
    pub fn get(&self, element: usize, component: usize) -> f64 {
        let i = element * self.width + component;
        let scale = |v: f64, max: f64| if self.normalized { (v / max).max(-1.) } else { v };
        match &self.data {
            Data::I8(v) => scale(v[i].into(), 127.),
            Data::U8(v) => scale(v[i].into(), 255.),
            Data::I16(v) => scale(v[i].into(), 32767.),
            Data::U16(v) => scale(v[i].into(), 65535.),
            Data::U32(v) => v[i].into(),
            Data::F32(v) => v[i].into(),
        }
    }

    pub fn to_floats(&self) -> Vec<f32> {
        if let Data::F32(v) = &self.data {
            return v.clone();
        }
        (0..self.len()).flat_map(|e| (0..self.width).map(move |c| self.get(e, c) as f32)).collect()
    }

    pub fn indices(&self) -> Vec<u32> {
        (0..self.len()).map(|i| self.get(i, 0) as u32).collect()
    }

    /// The listed elements, in that order.
    pub fn select(&self, elements: &[u32]) -> Self {
        let w = self.width;
        macro_rules! pick {
            ($kind:ident, $v:expr) => {
                Data::$kind(elements.iter().flat_map(|&e| $v[e as usize * w..][..w].iter().copied()).collect())
            };
        }
        let data = match &self.data {
            Data::I8(v) => pick!(I8, v),
            Data::U8(v) => pick!(U8, v),
            Data::I16(v) => pick!(I16, v),
            Data::U16(v) => pick!(U16, v),
            Data::U32(v) => pick!(U32, v),
            Data::F32(v) => pick!(F32, v),
        };
        Self { data, ..*self }
    }

    /// Replace the listed elements, as sparse accessors do.
    pub fn overwrite(&mut self, elements: &[u32], values: &Self) -> Result<()> {
        let (w, len) = (self.width, self.len());
        if elements.len() != values.len() || elements.iter().any(|&e| e as usize >= len) {
            return Err("a sparse accessor has an index out of range".into());
        }
        macro_rules! put {
            ($to:expr, $from:expr) => {
                elements.iter().zip($from.chunks_exact(w)).for_each(|(&e, v)| $to[e as usize * w..][..w].copy_from_slice(v))
            };
        }
        match (&mut self.data, &values.data) {
            (Data::I8(a), Data::I8(b)) => put!(a, b),
            (Data::U8(a), Data::U8(b)) => put!(a, b),
            (Data::I16(a), Data::I16(b)) => put!(a, b),
            (Data::U16(a), Data::U16(b)) => put!(a, b),
            (Data::U32(a), Data::U32(b)) => put!(a, b),
            (Data::F32(a), Data::F32(b)) => put!(a, b),
            _ => return Err("a sparse accessor mixes component types".into()),
        }
        Ok(())
    }

    /// Little-endian bytes with every element padded to a multiple of `align`.
    pub fn bytes(&self, align: usize) -> (Vec<u8>, usize) {
        let raw: Vec<u8> = each!(&self.data, v => v.iter().flat_map(|x| x.to_le_bytes()).collect());
        let size = raw.len().checked_div(self.len()).unwrap_or(1).max(1);
        let stride = size.next_multiple_of(align);
        if stride == size {
            return (raw, size);
        }
        (raw.chunks(size).flat_map(|e| e.iter().copied().chain(std::iter::repeat_n(0, stride - size))).collect(), stride)
    }

    /// Smallest and largest stored value of each component, as glTF wants them.
    pub fn bounds(&self) -> (Vec<f64>, Vec<f64>) {
        let stored = Self { normalized: false, data: self.data.clone(), width: self.width };
        let fold = |f: fn(f64, f64) -> f64, start| (0..self.width).map(|c| (0..self.len()).map(|e| stored.get(e, c)).fold(start, f)).collect();
        (fold(f64::min, f64::INFINITY), fold(f64::max, f64::NEG_INFINITY))
    }
}

pub fn component_size(component: u64) -> Result<usize> {
    Ok(match component {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        other => return Err(format!("unknown component type {other}")),
    })
}

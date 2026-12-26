//! Loops over pixels with several of them at once. One loop is written, and [`run`] picks what the processor can do: 4 values with NEON on ARM and
//! with SSE2 on every x86-64, 8 with AVX2 and FMA where they are.
//!
//! Values are read and written in blocks of [`BLOCK`], which is a whole number of vectors everywhere. So there is one check of the limits for a
//! block, and none of the loops needs unsafe code.

/// So many values are taken at a time.
pub const BLOCK: usize = 32;

pub type Block = [f32; BLOCK];

/// The block that begins at `at`.
#[inline(always)]
pub fn block(d: &[f32], at: usize) -> &Block {
    d[at..][..BLOCK].try_into().expect("a block")
}

#[inline(always)]
pub fn block_mut(d: &mut [f32], at: usize) -> &mut Block {
    (&mut d[at..][..BLOCK]).try_into().expect("a block")
}

/// A vector of the processor. Only [`run`] hands out a kind of them, because the processor has to have it.
pub trait Lanes: Copy {
    /// How many values it holds; [`BLOCK`] is a multiple of it.
    const N: usize;
    /// The vector number `i` of a block.
    fn load(b: &Block, i: usize) -> Self;
    fn store(self, b: &mut Block, i: usize);
    fn all(v: f32) -> Self;
    fn plus(self, o: Self) -> Self;
    fn minus(self, o: Self) -> Self;
    fn times(self, o: Self) -> Self;
    fn over(self, o: Self) -> Self;
    fn least(self, o: Self) -> Self;
    fn most(self, o: Self) -> Self;
    /// `self + a * b`
    fn plus_product(self, a: Self, b: Self) -> Self;
    /// Itself where `o` is above 0, and 0 elsewhere.
    fn where_above_zero(self, o: Self) -> Self;
}

/// A loop that can be run with any vectors. `run` and what it calls should be `#[inline(always)]`, so that all of it is compiled for them.
/// For the same reason, `map` of an array should not be used on vectors: it stays a function of its own, which on x86 is compiled without AVX2 and
/// is slow.
pub trait Loop {
    fn run<L: Lanes>(self);
}

/// Runs it with the widest vectors that there are. This is a function call of its own, which keeps loops from getting into each other's way: with
/// several in one function there are not enough registers. So one loop should be one [`Loop`], and as much work as a row of pixels.
#[inline(never)]
pub fn run(l: impl Loop) {
    #[cfg(target_arch = "aarch64")]
    l.run::<arm::Four>();
    #[cfg(target_arch = "x86_64")]
    {
        if x86::is_modern() {
            // SAFETY: it was just asked whether the processor has them
            unsafe { x86::modern(l) }
        } else {
            l.run::<x86::Four>();
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    l.run::<plain::One>();
}

/// Runs it as on a processor that has nothing special, to compare.
#[doc(hidden)]
pub fn run_plain(l: impl Loop) {
    l.run::<plain::One>();
}

macro_rules! lanes {
    ($name:ident, $of:ty, $n:literal, $load:expr, $store:expr, $all:expr, $plus:expr, $minus:expr, $times:expr, $over:expr, $least:expr, $most:expr, $product:expr, $above:expr) => {
        #[derive(Clone, Copy)]
        pub struct $name($of);

        // SAFETY of all of them: `run` makes sure that the processor has the instructions, and nobody else can name this type. A block has
        // room for the vector, which is checked.
        #[allow(unused_unsafe, clippy::redundant_closure_call)]
        impl super::Lanes for $name {
            const N: usize = $n;
            #[inline(always)]
            fn load(b: &super::Block, i: usize) -> Self {
                let v: &[f32; $n] = b[i * $n..][..$n].try_into().expect("a vector");
                $name(unsafe { $load(v.as_ptr()) })
            }
            #[inline(always)]
            fn store(self, b: &mut super::Block, i: usize) {
                let v: &mut [f32; $n] = (&mut b[i * $n..][..$n]).try_into().expect("a vector");
                unsafe { $store(v.as_mut_ptr(), self.0) }
            }
            #[inline(always)]
            fn all(v: f32) -> Self {
                $name(unsafe { $all(v) })
            }
            #[inline(always)]
            fn plus(self, o: Self) -> Self {
                $name(unsafe { $plus(self.0, o.0) })
            }
            #[inline(always)]
            fn minus(self, o: Self) -> Self {
                $name(unsafe { $minus(self.0, o.0) })
            }
            #[inline(always)]
            fn times(self, o: Self) -> Self {
                $name(unsafe { $times(self.0, o.0) })
            }
            #[inline(always)]
            fn over(self, o: Self) -> Self {
                $name(unsafe { $over(self.0, o.0) })
            }
            #[inline(always)]
            fn least(self, o: Self) -> Self {
                $name(unsafe { $least(self.0, o.0) })
            }
            #[inline(always)]
            fn most(self, o: Self) -> Self {
                $name(unsafe { $most(self.0, o.0) })
            }
            #[inline(always)]
            fn plus_product(self, a: Self, b: Self) -> Self {
                $name(unsafe { $product(self.0, a.0, b.0) })
            }
            #[inline(always)]
            fn where_above_zero(self, o: Self) -> Self {
                $name(unsafe { $above(self.0, o.0) })
            }
        }
    };
}

mod plain {
    lanes!(
        One,
        f32,
        1,
        |p: *const f32| *p,
        |p: *mut f32, v: f32| *p = v,
        |v: f32| v,
        |a: f32, b: f32| a + b,
        |a: f32, b: f32| a - b,
        |a: f32, b: f32| a * b,
        |a: f32, b: f32| a / b,
        f32::min,
        f32::max,
        |s: f32, a: f32, b: f32| s + a * b,
        |v: f32, o: f32| if o > 0.0 { v } else { 0.0 }
    );
}

#[cfg(target_arch = "aarch64")]
mod arm {
    use std::arch::aarch64::*;

    #[inline(always)]
    fn above(v: float32x4_t, o: float32x4_t) -> float32x4_t {
        // SAFETY: every 64-bit ARM processor has NEON
        unsafe { vreinterpretq_f32_u32(vandq_u32(vreinterpretq_u32_f32(v), vcgtzq_f32(o))) }
    }

    lanes!(
        Four,
        float32x4_t,
        4,
        vld1q_f32,
        vst1q_f32,
        vdupq_n_f32,
        vaddq_f32,
        vsubq_f32,
        vmulq_f32,
        vdivq_f32,
        vminq_f32,
        vmaxq_f32,
        vfmaq_f32,
        above
    );
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use std::arch::x86_64::*;

    pub fn is_modern() -> bool {
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
    }

    #[target_feature(enable = "avx2,fma")]
    pub fn modern(l: impl super::Loop) {
        l.run::<Eight>();
    }

    #[inline(always)]
    fn product4(s: __m128, a: __m128, b: __m128) -> __m128 {
        // SAFETY: every x86-64 processor has SSE2
        unsafe { _mm_add_ps(s, _mm_mul_ps(a, b)) }
    }

    #[inline(always)]
    fn above4(v: __m128, o: __m128) -> __m128 {
        // SAFETY: as before
        unsafe { _mm_and_ps(v, _mm_cmpgt_ps(o, _mm_setzero_ps())) }
    }

    /// # Safety
    /// The processor has to have FMA.
    #[inline(always)]
    unsafe fn product8(s: __m256, a: __m256, b: __m256) -> __m256 {
        unsafe { _mm256_fmadd_ps(a, b, s) }
    }

    /// # Safety
    /// The processor has to have AVX.
    #[inline(always)]
    unsafe fn above8(v: __m256, o: __m256) -> __m256 {
        unsafe { _mm256_and_ps(v, _mm256_cmp_ps::<_CMP_GT_OQ>(o, _mm256_setzero_ps())) }
    }

    lanes!(
        Four,
        __m128,
        4,
        _mm_loadu_ps,
        _mm_storeu_ps,
        _mm_set1_ps,
        _mm_add_ps,
        _mm_sub_ps,
        _mm_mul_ps,
        _mm_div_ps,
        _mm_min_ps,
        _mm_max_ps,
        product4,
        above4
    );
    lanes!(
        Eight,
        __m256,
        8,
        _mm256_loadu_ps,
        _mm256_storeu_ps,
        _mm256_set1_ps,
        _mm256_add_ps,
        _mm256_sub_ps,
        _mm256_mul_ps,
        _mm256_div_ps,
        _mm256_min_ps,
        _mm256_max_ps,
        product8,
        above8
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    struct All<'a>(&'a Block, &'a Block, &'a mut Vec<Block>);

    impl Loop for All<'_> {
        #[inline(always)]
        fn run<L: Lanes>(self) {
            let ways: [fn(L, L) -> L; 8] = [
                |a, b| a.plus(b),
                |a, b| a.minus(b),
                |a, b| a.times(b),
                |a, b| a.over(b),
                |a, b| a.least(b),
                |a, b| a.most(b),
                |a, b| a.plus_product(b, L::all(3.0)),
                |a, b| a.where_above_zero(b),
            ];
            assert_eq!(BLOCK % L::N, 0);
            for way in ways {
                let mut o = [0.0; BLOCK];
                (0..BLOCK / L::N).for_each(|i| way(L::load(self.0, i), L::load(self.1, i)).store(&mut o, i));
                self.2.push(o);
            }
        }
    }

    #[test]
    fn every_kind_of_vector_calculates_the_same() {
        let a: Block = std::array::from_fn(|i| i as f32 * 0.5 - 3.0);
        let b: Block = std::array::from_fn(|i| 4.0 - i as f32 * 0.25 + if i == 16 { 0.0 } else { 0.125 });
        let (mut best, mut plain) = (vec![], vec![]);
        run(All(&a, &b, &mut best));
        run_plain(All(&a, &b, &mut plain));
        #[cfg(target_arch = "x86_64")]
        {
            let mut old = vec![];
            All(&a, &b, &mut old).run::<x86::Four>();
            assert_eq!(old, plain);
        }
        assert_eq!(best, plain);
        assert_eq!((plain[0][1], plain[6][0], plain[7][31]), (a[1] + b[1], a[0] + 3.0 * b[0], 0.0));
    }

    #[test]
    fn a_block_begins_where_it_is_told() {
        let mut d: Vec<f32> = (0..40).map(|i| i as f32).collect();
        assert_eq!((block(&d, 8)[0], block(&d, 8)[31]), (8.0, 39.0));
        block_mut(&mut d, 3)[0] = 9.0;
        assert_eq!(d[3], 9.0);
    }
}

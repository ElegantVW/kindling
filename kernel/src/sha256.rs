//! SHA-256. FIPS 180-4. In-tree, `no_std`, no crate.

const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Hasher {
    h: [u32; 8],
    buf: [u8; 64],
    nbuf: usize,
    nbits: u64,
}

impl Hasher {
    pub const fn new() -> Self {
        Self {
            h: H0,
            buf: [0; 64],
            nbuf: 0,
            nbits: 0,
        }
    }

    pub fn update(&mut self, msg: &[u8]) {
        for &b in msg {
            self.buf[self.nbuf] = b;
            self.nbuf += 1;
            self.nbits = self.nbits.wrapping_add(8);
            if self.nbuf == 64 {
                compress(&mut self.h, &self.buf);
                self.nbuf = 0;
            }
        }
    }

    pub fn finish(mut self) -> [u8; 32] {
        self.buf[self.nbuf] = 0x80;
        self.nbuf += 1;
        if self.nbuf > 56 {
            while self.nbuf < 64 {
                self.buf[self.nbuf] = 0;
                self.nbuf += 1;
            }
            compress(&mut self.h, &self.buf);
            self.nbuf = 0;
        }
        while self.nbuf < 56 {
            self.buf[self.nbuf] = 0;
            self.nbuf += 1;
        }
        let n = self.nbits.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            self.buf[56 + i] = n[i];
            i += 1;
        }
        compress(&mut self.h, &self.buf);
        let mut out = [0u8; 32];
        i = 0;
        while i < 8 {
            let w = self.h[i].to_be_bytes();
            out[i * 4] = w[0];
            out[i * 4 + 1] = w[1];
            out[i * 4 + 2] = w[2];
            out[i * 4 + 3] = w[3];
            i += 1;
        }
        out
    }
}

#[allow(dead_code)]
pub fn hash(msg: &[u8]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(msg);
    h.finish()
}

/// HMAC-SHA256. RFC 2104. The key is hashed down when it is longer than the block.
pub fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let h = hash(key);
        let mut i = 0usize;
        while i < 32 {
            k[i] = h[i];
            i += 1;
        }
    } else {
        let mut i = 0usize;
        while i < key.len() {
            k[i] = key[i];
            i += 1;
        }
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    let mut i = 0usize;
    while i < 64 {
        ipad[i] = k[i] ^ 0x36;
        opad[i] = k[i] ^ 0x5c;
        i += 1;
    }
    let mut inner = Hasher::new();
    inner.update(&ipad);
    inner.update(msg);
    let ih = inner.finish();
    let mut outer = Hasher::new();
    outer.update(&opad);
    outer.update(&ih);
    outer.finish()
}

/// PBKDF2-HMAC-SHA256, one block (32 bytes). RFC 8018. `rounds` is the stretch.
pub fn pbkdf2(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut block = [0u8; 128];
    let mut n = 0usize;
    while n < salt.len() && n < 96 {
        block[n] = salt[n];
        n += 1;
    }
    block[n] = 0;
    block[n + 1] = 0;
    block[n + 2] = 0;
    block[n + 3] = 1;
    let mut u = hmac(password, &block[..n + 4]);
    let mut t = u;
    let mut r = 1u32;
    while r < rounds {
        u = hmac(password, &u);
        let mut i = 0usize;
        while i < 32 {
            t[i] ^= u[i];
            i += 1;
        }
        r += 1;
    }
    t
}

fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    let mut t = 0usize;
    while t < 16 {
        w[t] = u32::from_be_bytes([
            block[t * 4],
            block[t * 4 + 1],
            block[t * 4 + 2],
            block[t * 4 + 3],
        ]);
        t += 1;
    }
    while t < 64 {
        let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
        let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
        w[t] = w[t - 16]
            .wrapping_add(s0)
            .wrapping_add(w[t - 7])
            .wrapping_add(s1);
        t += 1;
    }
    let mut a = h[0];
    let mut b = h[1];
    let mut c = h[2];
    let mut d = h[3];
    let mut e = h[4];
    let mut f = h[5];
    let mut g = h[6];
    let mut hh = h[7];
    t = 0;
    while t < 64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[t])
            .wrapping_add(w[t]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
        t += 1;
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

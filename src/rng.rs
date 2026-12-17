//! Sorteio do próprio sistema operacional, sem crates.
//!
//! - Windows: `BCryptGenRandom` (bcrypt.dll), com `BCRYPT_USE_SYSTEM_PREFERRED_RNG`.
//! - macOS: `getentropy` (libSystem), no máximo 256 bytes por chamada.
//! - Linux e outros Unix: `getrandom` (libc), repetindo se for interrompido.
//!
//! Em cima disso: número uniforme sem viés (amostragem por rejeição) e
//! embaralhamento Fisher–Yates. Se o sistema falhar, o programa avisa e
//! não sorteia; nunca cai num gerador fraco.

use std::io;

#[cfg(windows)]
mod sys {
    use std::io;

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            h_algorithm: *mut core::ffi::c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }

    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

    pub fn fill(buf: &mut [u8]) -> io::Result<()> {
        for chunk in buf.chunks_mut(u32::MAX as usize) {
            // SAFETY: o ponteiro e o tamanho descrevem exatamente `chunk`, que é
            // gravável; com BCRYPT_USE_SYSTEM_PREFERRED_RNG o primeiro argumento é NULL.
            let status = unsafe {
                BCryptGenRandom(
                    core::ptr::null_mut(),
                    chunk.as_mut_ptr(),
                    chunk.len() as u32,
                    BCRYPT_USE_SYSTEM_PREFERRED_RNG,
                )
            };
            if status != 0 {
                return Err(io::Error::other(format!(
                    "BCryptGenRandom falhou (NTSTATUS {:#x})",
                    status as u32
                )));
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod sys {
    use std::io;

    extern "C" {
        fn getentropy(buf: *mut u8, buflen: usize) -> i32;
    }

    pub fn fill(buf: &mut [u8]) -> io::Result<()> {
        for chunk in buf.chunks_mut(256) {
            // SAFETY: ponteiro e tamanho descrevem `chunk`, gravável e <= 256 bytes.
            if unsafe { getentropy(chunk.as_mut_ptr(), chunk.len()) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod sys {
    use std::io;

    extern "C" {
        fn getrandom(buf: *mut u8, buflen: usize, flags: u32) -> isize;
    }

    pub fn fill(buf: &mut [u8]) -> io::Result<()> {
        let mut done = 0;
        while done < buf.len() {
            let rest = &mut buf[done..];
            // SAFETY: ponteiro e tamanho descrevem `rest`, que é gravável.
            let n = unsafe { getrandom(rest.as_mut_ptr(), rest.len(), 0) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if n == 0 {
                return Err(io::Error::other("getrandom não devolveu bytes"));
            }
            done += n as usize;
        }
        Ok(())
    }
}

#[cfg(not(any(windows, unix)))]
mod sys {
    use std::io;
    pub fn fill(_buf: &mut [u8]) -> io::Result<()> {
        Err(io::Error::other("sistema sem gerador aleatório conhecido"))
    }
}

/// Fonte de bytes aleatórios. O trait permite um gerador determinístico nos testes.
pub trait Fonte {
    fn bytes(&mut self, buf: &mut [u8]) -> io::Result<()>;

    fn u64(&mut self) -> io::Result<u64> {
        let mut b = [0u8; 8];
        self.bytes(&mut b)?;
        Ok(u64::from_le_bytes(b))
    }

    /// Inteiro uniforme em `0..n`, sem viés de módulo. `n` precisa ser > 0.
    fn abaixo(&mut self, n: u64) -> io::Result<u64> {
        assert!(n > 0, "abaixo(0) não existe");
        // Descarta a faixa inicial incompleta: sobra um múltiplo exato de n.
        let limite = u64::MAX - (u64::MAX % n);
        loop {
            let x = self.u64()?;
            if x < limite {
                return Ok(x % n);
            }
        }
    }

    /// Embaralha no lugar (Fisher–Yates).
    fn embaralhar<T>(&mut self, v: &mut [T]) -> io::Result<()> {
        for i in (1..v.len()).rev() {
            let j = self.abaixo(i as u64 + 1)? as usize;
            v.swap(i, j);
        }
        Ok(())
    }

    /// Índice uniforme em `0..len`.
    fn indice(&mut self, len: usize) -> io::Result<usize> {
        Ok(self.abaixo(len as u64)? as usize)
    }
}

/// Gerador do sistema.
pub struct Sistema;

impl Fonte for Sistema {
    fn bytes(&mut self, buf: &mut [u8]) -> io::Result<()> {
        sys::fill(buf)
    }
}

/// Gerador determinístico só para testes (splitmix64). Não usar para jogos.
#[cfg(test)]
pub struct Semente(pub u64);

#[cfg(test)]
impl Fonte for Semente {
    fn bytes(&mut self, buf: &mut [u8]) -> io::Result<()> {
        for b in buf.iter_mut() {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = (z ^ (z >> 31)) as u8;
        }
        Ok(())
    }
}

/// Texto hexadecimal aleatório (tokens, nomes únicos).
pub fn hex_aleatorio(bytes: usize) -> io::Result<String> {
    let mut b = vec![0u8; bytes];
    sys::fill(&mut b)?;
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes * 2);
    for x in &b {
        let _ = write!(s, "{:02x}", x);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sistema_entrega_bytes_diferentes() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        Sistema.bytes(&mut a).unwrap();
        Sistema.bytes(&mut b).unwrap();
        assert_ne!(a, b);
        assert!(a.iter().any(|&x| x != 0));
    }

    #[test]
    fn buffer_grande_e_vazio() {
        let mut big = vec![0u8; 5000];
        Sistema.bytes(&mut big).unwrap();
        assert!(big.iter().filter(|&&x| x == 0).count() < 200);
        Sistema.bytes(&mut []).unwrap();
    }

    #[test]
    fn abaixo_fica_no_intervalo() {
        let mut r = Sistema;
        for n in [1u64, 2, 6, 25, 60, 80, 1000] {
            for _ in 0..2000 {
                assert!(r.abaixo(n).unwrap() < n);
            }
        }
    }

    /// Qui-quadrado: conta quantas vezes cada valor sai e compara com o esperado.
    fn qui_quadrado(contagens: &[u64], total: u64) -> f64 {
        let esperado = total as f64 / contagens.len() as f64;
        contagens.iter().map(|&c| (c as f64 - esperado).powi(2) / esperado).sum()
    }

    #[test]
    fn qui_quadrado_um_milhao_de_sorteios() {
        // 60 valores, 59 graus de liberdade: o valor crítico para p = 0,001 é ~109,96.
        let mut r = Sistema;
        let mut cont = vec![0u64; 60];
        let total = 1_000_000;
        for _ in 0..total {
            cont[r.abaixo(60).unwrap() as usize] += 1;
        }
        let chi = qui_quadrado(&cont, total);
        assert!(chi < 109.96, "qui-quadrado alto demais: {}", chi);
    }

    #[test]
    fn qui_quadrado_de_cada_posicao_no_embaralhamento() {
        // Cada número deve aparecer em cada posição com a mesma frequência.
        let mut r = Semente(7);
        let rounds = 120_000u64;
        let mut pos = vec![vec![0u64; 10]; 10];
        for _ in 0..rounds {
            let mut v: Vec<usize> = (0..10).collect();
            r.embaralhar(&mut v).unwrap();
            for (i, &x) in v.iter().enumerate() {
                pos[i][x] += 1;
            }
        }
        for linha in &pos {
            let chi = qui_quadrado(linha, rounds);
            assert!(chi < 27.88, "qui-quadrado alto demais: {}", chi); // 9 gl, p=0,001
        }
    }

    #[test]
    fn embaralhar_preserva_elementos() {
        let mut r = Semente(3);
        let mut v: Vec<u8> = (1..=60).collect();
        r.embaralhar(&mut v).unwrap();
        let mut s = v.clone();
        s.sort();
        assert_eq!(s, (1..=60).collect::<Vec<u8>>());
        assert_ne!(v, s, "muito improvável continuar ordenado");
    }

    #[test]
    fn token_hex() {
        let t = hex_aleatorio(16).unwrap();
        assert_eq!(t.len(), 32);
        assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
    }
}

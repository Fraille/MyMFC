//! One operation per child. Only ciphertext, credentials and typed instructions enter.
//! No database handles, file paths, RPC endpoints or arbitrary signing payloads.
use super::*;
use serde::{Deserialize, Serialize};
use std::io::{IsTerminal, Read, Write};
use zeroize::Zeroize;
const LIMIT: usize = 16384;
#[derive(Serialize, Deserialize)]
pub(super) struct Secret(pub(super) String);
impl Secret {
    pub(super) fn new(s: &str) -> Self {
        Self(s.to_owned())
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize()
    }
}
#[derive(Serialize, Deserialize)]
pub(super) enum Request {
    Generate,
    Preview(Secret),
    Import(Secret, String, Secret),
    Verify(Record, String, Secret),
    Rotate(Record, String, Secret, Secret),
    Export(Record, String, Secret, Secret),
    Inspect(Vec<u8>, Secret),
    Restore(Vec<u8>, String, Secret, Secret),
    Sign(Record, String, Secret, crate::transfer::Payment),
}
#[derive(Serialize, Deserialize)]
pub(super) enum Reply {
    Phrase(Secret),
    Address(String),
    Verified,
    Sealed(Record),
    Backup(Vec<u8>),
    Signature(Vec<u8>),
}

fn perform(op: Request) -> Result<Reply> {
    use Request::*;
    Ok(match op {
        Generate => {
            let entropy = Zeroizing::new(random::<16>()?);
            Reply::Phrase(Secret(Mnemonic::from_entropy(&*entropy)?.to_string()))
        }
        Preview(words) => Reply::Address(address(&parse(&words.0)?)?),
        Import(words, a, p) => Reply::Sealed(seal(&parse(&words.0)?, &a, &p.0)?),
        Verify(row, a, p) => {
            unlock(row, &a, &p.0)?;
            Reply::Verified
        }
        Rotate(row, a, p, next) => {
            ensure!(p.0 != next.0, "Unchanged");
            Reply::Sealed(seal(&unlock(row, &a, &p.0)?, &a, &next.0)?)
        }
        Export(row, a, p, pass) => {
            ensure!(p.0 != pass.0, "Passwords must differ");
            Reply::Backup(backup::encode(&unlock(row, &a, &p.0)?, &pass.0)?)
        }
        Inspect(data, pass) => Reply::Address(address(&backup::decode(&data, &pass.0)?)?),
        Restore(data, a, pass, p) => {
            ensure!(p.0 != pass.0, "Passwords must differ");
            Reply::Sealed(seal(&backup::decode(&data, &pass.0)?, &a, &p.0)?)
        }
        Sign(row, a, p, payment) => {
            let payload = payment.payload(&a)?;
            Reply::Signature(sign(&unlock(row, &a, &p.0)?, &payload)?.to_vec())
        }
    })
}

fn encode(v: &impl Serialize) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(LIMIT));
    serde_json::to_writer(&mut *bytes, v)?;
    ensure!(bytes.len() <= LIMIT, "Size limit");
    Ok(bytes)
}
fn read(mut input: impl Read) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(vec![0u8; LIMIT + 1]);
    let mut used = 0;
    loop {
        let n = input.read(&mut bytes[used..])?;
        if n == 0 {
            break;
        }
        used += n;
        ensure!(used <= LIMIT, "Size limit");
    }
    bytes.truncate(used);
    Ok(bytes)
}
fn dispatch(input: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let op = serde_json::from_slice(input)?;
    encode(&perform(op)?)
}

pub(crate) fn serve() -> ! {
    std::panic::set_hook(Box::new(|_| {}));
    let result = (|| -> Result<()> {
        ensure!(
            !std::io::stdin().is_terminal() && !std::io::stdout().is_terminal(),
            "Pipes required"
        );
        let response = dispatch(&read(std::io::stdin().lock())?)?;
        let mut out = std::io::stdout().lock();
        out.write_all(&response)?;
        out.flush()?;
        Ok(())
    })();
    std::process::exit(if result.is_ok() { 0 } else { 1 })
}

pub(super) fn call(request: Request) -> Result<Reply> {
    #[cfg(not(test))]
    static SLOT: Mutex<()> = Mutex::new(());
    #[cfg(not(test))]
    let _slot = SLOT
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Wallet worker busy"))?;
    let message = encode(&request)?;
    drop(request);
    #[cfg(test)]
    let output = dispatch(&message)?;
    #[cfg(not(test))]
    let output = run(&message)?;
    Ok(serde_json::from_slice(&output)?)
}

#[cfg(not(test))]
fn run(message: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    use std::{
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    let mut cmd = Command::new(std::env::current_exe()?);
    // No user-supplied program path, shell, inherited application options or secrets.
    cmd.env_clear();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .arg("--wallet-worker-v1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = child.stdin.take().context("Worker input")?;
    let output = child.stdout.take().context("Worker output")?;
    thread::scope(|scope| {
        let io = scope.spawn(move || {
            input.write_all(message)?;
            drop(input);
            read(output)
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    ensure!(status.success(), "Wallet operation rejected");
                    return io.join().map_err(|_| anyhow::anyhow!("Worker failed"))?;
                }
                Ok(None) if start.elapsed() < Duration::from_secs(30) => {
                    thread::sleep(Duration::from_millis(10))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    anyhow::bail!("Worker unavailable")
                }
            }
        }
    })
}

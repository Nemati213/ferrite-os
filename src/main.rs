use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

const DISK_SIZE: u64 = 4 * 1024 * 1024;
const QEMU_DEFAULT_PATH: &str = r"C:\Program Files\qemu\qemu-system-x86_64.exe";

fn main() {
    let bios_image = env!("BIOS_PATH");

    let disk_image = Path::new(env!("CARGO_MANIFEST_DIR")).join("disk.img");
    if let Err(err) = ensure_disk_image(&disk_image) {
        eprintln!("Не удалось создать {}: {err}", disk_image.display());
        exit(1);
    }

    let qemu = find_qemu();
    let mut cmd = Command::new(&qemu);
    cmd.arg("-drive")
        .arg(format!("format=raw,file={bios_image},if=ide,index=0"))
        .arg("-drive")
        .arg(format!(
            "format=raw,file={},if=ide,index=1",
            disk_image.display()
        ))
        .arg("-serial")
        .arg("stdio");

    let status = match cmd.status() {
        Ok(status) => status,
        Err(err) => {
            eprintln!("Не удалось запустить QEMU ({}): {err}", qemu.display());
            eprintln!("Установите QEMU или укажите путь к нему в переменной окружения QEMU.");
            exit(1);
        }
    };
    exit(status.code().unwrap_or(1));
}

fn ensure_disk_image(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    let file = File::create(path)?;
    file.set_len(DISK_SIZE)?;
    println!("Создан чистый диск {}", path.display());
    Ok(())
}

fn find_qemu() -> PathBuf {
    if let Some(path) = std::env::var_os("QEMU") {
        return PathBuf::from(path);
    }
    let default = PathBuf::from(QEMU_DEFAULT_PATH);
    if default.exists() {
        return default;
    }
    PathBuf::from("qemu-system-x86_64")
}

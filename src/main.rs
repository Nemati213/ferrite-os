// Программа запуска: `cargo run` запускает её на Windows, а она стартует QEMU
// с загрузочным образом ядра и диском для файловой системы.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

/// Размер диска с данными: 4 МиБ = 8192 сектора по 512 байт.
const DISK_SIZE: u64 = 4 * 1024 * 1024;

/// Куда QEMU устанавливается на Windows по умолчанию.
const QEMU_DEFAULT_PATH: &str = r"C:\Program Files\qemu\qemu-system-x86_64.exe";

fn main() {
    // Путь к образу передал build.rs во время сборки.
    let bios_image = env!("BIOS_PATH");

    // disk.img лежит в корне проекта, рядом с Cargo.toml.
    let disk_image = Path::new(env!("CARGO_MANIFEST_DIR")).join("disk.img");
    if let Err(err) = ensure_disk_image(&disk_image) {
        eprintln!("Не удалось создать {}: {err}", disk_image.display());
        exit(1);
    }

    let qemu = find_qemu();
    let mut cmd = Command::new(&qemu);
    cmd
        // Первый диск (primary master): загрузчик + ядро.
        .arg("-drive")
        .arg(format!("format=raw,file={bios_image},if=ide,index=0"))
        // Второй диск (primary slave): данные файловой системы.
        .arg("-drive")
        .arg(format!(
            "format=raw,file={},if=ide,index=1",
            disk_image.display()
        ))
        // Вывод последовательного порта COM1 — прямо в этот терминал.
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

/// Создаёт пустой (заполненный нулями) образ диска, если его ещё нет.
/// Существующий образ не трогаем: в нём лежат сохранённые файлы.
fn ensure_disk_image(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    let file = File::create(path)?;
    file.set_len(DISK_SIZE)?;
    println!("Создан чистый диск {}", path.display());
    Ok(())
}

/// Ищет QEMU: сначала переменная окружения QEMU, потом стандартный путь
/// установки, иначе надеемся, что qemu-system-x86_64 есть в PATH.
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

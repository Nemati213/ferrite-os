// Скрипт сборки: cargo запускает его перед компиляцией src/main.rs.
// Здесь мы берём уже собранное ядро и превращаем его в загрузочный образ диска.

use std::path::PathBuf;

fn main() {
    // Папка, куда build.rs может складывать свои файлы.
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo не передал OUT_DIR"));

    // Путь к собранному ядру. Переменную создаёт cargo, потому что ядро
    // подключено в Cargo.toml как зависимость-артефакт:
    // CARGO_BIN_FILE_<ИМЯ ЗАВИСИМОСТИ>_<ИМЯ БИНАРНИКА>.
    let kernel = PathBuf::from(
        std::env::var_os("CARGO_BIN_FILE_KERNEL_kernel").expect("cargo не передал путь к ядру"),
    );

    // Загрузчик (BIOS) + ядро = образ диска, который может загрузить QEMU.
    let bios_path = out_dir.join("bios.img");
    bootloader::BiosBoot::new(&kernel)
        .create_disk_image(&bios_path)
        .expect("не удалось создать загрузочный образ");

    // Передаём путь к образу в src/main.rs: там он доступен как env!("BIOS_PATH").
    println!("cargo:rustc-env=BIOS_PATH={}", bios_path.display());
}

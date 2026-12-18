mod editor;
mod game;
mod hex;
mod screen;
mod snake;
mod tetris;

use crate::shell::Shell;

pub struct App {
    pub name: &'static str,
    pub usage: &'static str,
    pub description: &'static str,
    pub run: fn(&mut Shell, &str),
}

pub static APPS: &[App] = &[
    App {
        name: "edit",
        usage: "edit <path>",
        description: "text editor",
        run: editor::run,
    },
    App {
        name: "hex",
        usage: "hex <path>",
        description: "show the bytes of a file",
        run: hex::run,
    },
    App {
        name: "snake",
        usage: "snake",
        description: "the snake game",
        run: snake::run,
    },
    App {
        name: "tetris",
        usage: "tetris",
        description: "the tetris game",
        run: tetris::run,
    },
];

pub fn find(name: &str) -> Option<&'static App> {
    APPS.iter().find(|app| app.name == name)
}

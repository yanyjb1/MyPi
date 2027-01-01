// platform — the layer that asks the operating system and provides pure encoding: time, directories, environment, log, the shell, the process tree, the HTTP client, query percent-encoding, character references and the HTML tree.

pub mod base64;
pub mod entities;
pub mod entropy;
pub mod env;
pub(crate) mod html;
pub mod http;
pub mod image;
pub mod log;
pub mod mem;
pub mod os;
pub mod proc;
pub mod shell;
pub mod signal;
pub mod stop;
pub mod time;
pub mod url;
pub mod ws;

// platform — the layer that asks the operating system and provides pure encoding: time, stamps, directories, environment, log, the shell, the process tree, the HTTP client, query percent-encoding and character references.

pub mod entities;
pub mod entropy;
pub mod env;
pub mod http;
pub mod log;
pub mod mem;
pub mod os;
pub mod proc;
pub mod shell;
pub mod stamp;
pub mod stop;
pub mod time;
pub mod url;

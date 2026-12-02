//! `swoole::Server` operations. Rust decides every step and answers each fact or
//! effect from the records it lays out: the server's state, master.cc's method
//! context and the reactor-thread context, reading facts afresh. The interface
//! address table is Rust state (`local_addr`).
#![expect(
    clippy::disallowed_types,
    reason = "existing uses; tools/budget.py counts them down (docs/migration.md#data-layout)"
)]
#![cfg_attr(
    not(test),
    deny(
        clippy::undocumented_unsafe_blocks,
        clippy::multiple_unsafe_ops_per_block
    )
)]
pub use base_factory::SendData;
pub use commands::{CommandCallback, CommandHandler};
pub use server_methods::{
    swr_v1_server_add_command, swr_v1_server_command, swr_v1_server_command_forget,
    swr_v1_server_command_result,
};

// Thread-local role values from Server::ThreadType.
const THREAD_MASTER: u8 = 1;
const THREAD_REACTOR: u8 = 2;
/// The role of a server worker thread.
pub const THREAD_WORKER: u8 = 4;

mod admin;
mod base_factory;
pub mod callbacks;
mod commands;
mod config;
mod conn_io;
mod connection;
mod control;
mod dispatch;
mod dtls;
pub mod event_worker;
pub mod factory;
#[cfg(test)]
mod fixture;
mod hybrid;
mod json;
pub mod local_addr;
pub mod manager;
mod master_ops;
mod objects;
mod pool_native;
pub mod process_worker;
pub use pool_native::process_pool_native;
pub mod port_config;
pub mod port_tls;
mod process_factory;
pub mod reactor_entry;
mod reactor_handle;
mod reactor_io;
mod reactor_ops;
pub mod reactor_process;
mod reactor_thread;
mod records;
mod send;
pub mod server_methods;
mod server_object;
mod shared;
mod startup;
mod state;
mod static_config;
pub mod static_handler;
pub mod static_select;
mod table;
pub mod task_result;
pub mod task_worker;
mod tcp_info;
pub mod thread_mode;
mod thread_ops;
pub mod view;
pub mod worker_methods;
pub use static_config::Collection as StaticCollection;

pub use records::{
    CloseReason, Closing, Connection, ConnectionRecord, Handshaking, Open, Requested, ServerTables,
    Session, SessionRecord, Slot, WebSocket, free_http_request,
};

pub use shared::{PortCounters, ServerCounters, swr_v1_server_shared_init};

pub use config::{DispatchMode, Mode, ServerConfig, Shared, TaskIpcMode};

/// `SW_THREAD`: whether this build has thread mode, as the extension's MINIT says.
pub static THREAD_SUPPORTED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
pub(crate) use state::TestServer;
pub use state::{Ports, PortsIter, ServerState, ServerText};

pub use admin::admin_register;
pub use server_object::SharedServer;
#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
pub use tcp_info::tcp_fields;

pub use reactor_ops::pool_bus_set_allocator;

#[cfg(test)]
#[path = "../../../tests/modules/ports/session_validation.rs"]
mod session_validation;

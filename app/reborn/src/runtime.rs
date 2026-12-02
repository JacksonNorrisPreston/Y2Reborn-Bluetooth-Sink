//! `Runtime`'s methods, by area (the struct and its small helpers are in main.rs).
mod art_owner;
#[cfg(test)]
pub(crate) use art_owner::keeps_art;
pub(crate) use art_owner::{art_owner_of, ArtOwner};
mod audio;
#[cfg(test)]
pub(crate) use audio::keep_live_parts;
mod effects;
mod idle;
mod platform;
mod queue;
mod radio;
mod receiver;
mod saver;
mod sleep;
mod themes;
mod transport;
mod whats_new;

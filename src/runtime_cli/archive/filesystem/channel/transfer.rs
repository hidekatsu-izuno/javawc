//! Direct transfer between two already-open archive file capabilities.

use crate::runtime_cli::MutexExt;
use std::sync::Arc;

use javawc::wasm::archive_runtime::{Import, MODULE, filesystem::channel as abi};
use wasmtime::{Caller, Linker, Result};
use wasmtime_wasi::filesystem::Descriptor;

use super::{File, Handle, channel, in_tokio};
use crate::runtime_cli::file_channel::copy;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NioChannelTransferRange.name(),
        |caller: Caller<'_, T>,
         receiver: Handle,
         peer: Handle,
         position: i64,
         count: i64,
         from: i32| {
            if super::Standard::number(&caller, &receiver)?.is_some()
                || super::Standard::number(&caller, &peer)?.is_some()
            {
                return Ok(abi::TRANSFER_FALLBACK);
            }
            let receiver = channel(&caller, &receiver)?;
            let peer = channel(&caller, &peer)?;
            if Arc::ptr_eq(receiver, peer) {
                return Ok(abi::TRANSFER_FALLBACK);
            }
            // Lock the two descriptors in a stable order.
            let receiver_first = Arc::as_ptr(receiver) < Arc::as_ptr(peer);
            let (first, second) = if receiver_first {
                (receiver, peer)
            } else {
                (peer, receiver)
            };
            let mut first = first.lock_unpoisoned();
            let mut second = second.lock_unpoisoned();
            let (receiver, peer) = if receiver_first {
                (&mut first, &mut second)
            } else {
                (&mut second, &mut first)
            };
            let (Some(receiver), Some(peer)) = (receiver.as_mut(), peer.as_mut()) else {
                return Ok(i64::from(abi::CLOSED));
            };
            let from = from != 0;
            let (source, target, read_at, write_at) = if from {
                (&*peer, &*receiver, peer.position as i64, position)
            } else {
                (&*receiver, &*peer, position, peer.position as i64)
            };
            let copied = direct(source, target, read_at, write_at, count)?;
            if copied > 0 {
                // The peer's side is sequential in both variants.
                peer.position += copied as u64;
            }
            Ok(copied)
        },
    )?;
    Ok(())
}

fn direct(source: &File, target: &File, read_at: i64, write_at: i64, count: i64) -> Result<i64> {
    if target.append || target.sync.is_some() {
        return Ok(abi::TRANSFER_FALLBACK);
    }
    let (Descriptor::File(source), Descriptor::File(target)) =
        (&source.descriptor, &target.descriptor)
    else {
        return Ok(abi::TRANSFER_FALLBACK);
    };
    let copied = in_tokio(copy::transfer(
        source.clone(),
        target.clone(),
        read_at,
        write_at,
        count,
    ))?;
    // Unsupported and failed native attempts leave both positioned cursors intact.
    Ok(if copied >= 0 {
        copied
    } else {
        abi::TRANSFER_FALLBACK
    })
}

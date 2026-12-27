//! Canonical bytes regenerated from the caller's validated tree. None of the
//! lengths here are ever read from the file to size an allocation.

use super::super::{Decision, Menu, Spot};
use chop_solver::cells::Storage;

pub(super) fn spot(spot: &Spot) -> Result<Vec<u8>, String> {
    // Exhaustive on purpose. New solver inputs need a model revision.
    let Spot {
        board,
        oop_range,
        ip_range,
        pot,
        stack,
        flop,
        turn,
        river,
        flop_ip,
        turn_ip,
        river_ip,
        allin_threshold,
        raise_cap,
        target_exploitability,
        max_iterations,
        threads,
        max_seconds,
        max_memory_mb,
        isomorphism,
        storage,
        after,
        lines,
        root_values,
        locks,
    } = spot;
    if !locks.is_empty() || *root_values || !after.is_empty() {
        return Err("snapshots require a street start without locks or root_values".into());
    }
    if board.len() + oop_range.len() + ip_range.len() > crate::MAX_INPUT_BYTES {
        return Err("snapshot board and ranges exceed 1 MiB".into());
    }
    let mut bytes = Vec::new();
    for text in [board, oop_range, ip_range] {
        bytes.extend((text.len() as u32).to_le_bytes());
        bytes.extend(text.as_bytes());
    }
    for value in [pot, stack, allin_threshold, target_exploitability] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(raise_cap.to_le_bytes());
    bytes.extend(max_iterations.to_le_bytes());
    bytes.extend((*threads as u64).to_le_bytes());
    // Explicit deadlines are strictly positive.
    bytes.extend(max_seconds.unwrap_or(0.).to_le_bytes());
    bytes.extend((*max_memory_mb as u64).to_le_bytes());
    bytes.push(u8::from(*isomorphism));
    bytes.push(match storage {
        Storage::F32 => 0,
        Storage::I16 => 1,
    });
    for menu in [
        flop.as_ref(),
        flop_ip.as_ref(),
        turn.as_ref(),
        turn_ip.as_ref(),
        Some(river),
        river_ip.as_ref(),
    ] {
        bytes.push(u8::from(menu.is_some()));
        if let Some(Menu {
            bet,
            bet_chips,
            raise,
            donk,
            raise_chips,
            raise_x,
            bet_geometric,
            allin,
        }) = menu
        {
            bytes.extend([
                u8::from(*bet_geometric),
                u8::from(*allin),
                u8::from(donk.is_some()),
            ]);
            for sizes in [bet, bet_chips, raise, raise_chips, raise_x]
                .into_iter()
                .chain(donk)
            {
                bytes.push(sizes.len() as u8);
                for size in sizes {
                    bytes.extend(size.to_le_bytes());
                }
            }
        }
    }
    // Tree::new expands lines in decision order. Each follows with its report.
    bytes.push(lines.len() as u8);
    Ok(bytes)
}

pub(super) fn decision(node: &Decision, hands: usize) -> Vec<u8> {
    let mut bytes = vec![
        node.player as u8,
        node.line.len() as u8,
        node.choices.len() as u8,
    ];
    bytes.extend((hands as u16).to_le_bytes());
    for key in &node.line {
        bytes.push(key.len() as u8);
        bytes.extend(key.as_bytes());
    }
    for choice in &node.choices {
        bytes.push(choice.key.len() as u8);
        bytes.extend(choice.key.as_bytes());
        bytes.extend(choice.action.amount.to_le_bytes());
    }
    bytes
}

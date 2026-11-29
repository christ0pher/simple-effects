//! The particle spreadsheet (SFX-136, SFX-137), pure: the rows of an emitter's batch sorted by a
//! column, a page of them, and the `particles` reply. The window (`ui`) and the control server
//! show what these functions give.

use bevy_simple_effects::simple_effects::{PARTICLE_COLUMNS, ParticleRow, RenderBatch};
use serde_json::{Value, json};

/// How the spreadsheet orders its rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Sort {
    /// A column of [`PARTICLE_COLUMNS`].
    pub column: String,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Sort {
            column: "index".into(),
            descending: false,
        }
    }
}

/// `rows` ordered by `sort` (SFX-137): by the column's value, ties (and NaNs, last) in the
/// batch's order; an unknown column is an error.
pub fn sorted(mut rows: Vec<ParticleRow>, sort: &Sort) -> Result<Vec<ParticleRow>, String> {
    if !PARTICLE_COLUMNS.contains(&sort.column.as_str()) {
        return Err(format!(
            "no column {} ({})",
            sort.column,
            PARTICLE_COLUMNS.join(", ")
        ));
    }
    let key = |r: &ParticleRow| r.column(&sort.column).unwrap_or(f32::NAN);
    rows.sort_by(|a, b| {
        let (x, y) = (key(a), key(b));
        let order = match (x.is_nan(), y.is_nan()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => return std::cmp::Ordering::Greater,
            (false, true) => return std::cmp::Ordering::Less,
            _ => x.total_cmp(&y),
        };
        if sort.descending {
            order.reverse()
        } else {
            order
        }
    });
    Ok(rows)
}

/// A float as JSON, rounded to 5 significant decimals' worth (`1e-5` steps) to keep replies short.
fn num(x: f32) -> Value {
    if x.is_finite() {
        json!(((x as f64) * 1e5).round() / 1e5)
    } else {
        Value::Null
    }
}

/// One row as JSON (SFX-137).
pub fn row_json(r: &ParticleRow) -> Value {
    json!({
        "index": r.index,
        "position": [num(r.position.x), num(r.position.y), num(r.position.z)],
        "velocity": [num(r.velocity.x), num(r.velocity.y), num(r.velocity.z)],
        "speed": num(r.velocity.length()),
        "size": num(r.size),
        "color": r.color.map(num),
        "rotation": num(r.rotation),
        "age": num(r.age),
        "lifetime": num(r.lifetime),
        "life": num(r.age_norm),
        "seed": r.seed,
        "custom": r.custom.iter().map(|c| c.map(num).to_vec()).collect::<Vec<_>>(),
    })
}

/// One emitter's page (SFX-137): its name, live count, capacity and the rows `offset ..
/// offset + limit` of its batch sorted by `sort`.
pub fn emitter_json(
    name: &str,
    batch: &RenderBatch,
    sort: &Sort,
    offset: usize,
    limit: usize,
) -> Result<Value, String> {
    let rows = sorted(batch.rows(), sort)?;
    let page: Vec<Value> = rows.iter().skip(offset).take(limit).map(row_json).collect();
    Ok(json!({
        "emitter": name,
        "live": batch.count,
        "capacity": batch.capacity,
        "offset": offset,
        "shown": page.len(),
        "particles": page,
    }))
}

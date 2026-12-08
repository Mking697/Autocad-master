//! Normal XCLIP's native INSERT -> extension dictionary -> ACAD_FILTER -> SPATIAL
//! graph (Autodesk DXF GUID 34F179D8-2030-47E4-8D49-F87B6538A05A and .NET GUID
//! 72029044-0840-4187-9A58-F2A4518E3A23). No private XDATA or invented inversion flag.
//!
//! DXF's 4x3 column-major convention uses row vectors: each four-value column is
//! [xx, yx, zx, tx]. Mat3 uses column vectors, so its equivalent sequence is
//! [a, c, 0, e, b, d, 0, f, 0, 0, zz, tz]. This also agrees with the independent
//! MIT-licensed ezdxf spatial_filter matrix loader, not just acadrust's own codec.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cadcraft_doc::foreign::ForeignObject;
use cadcraft_doc::{Drawing, Entity, EntityKind, EntityStore, Handle, Insert, InsertClip, LwPolyline, RawTag};
use cadcraft_dxf::{Tag, Version};
use cadcraft_geom::{Mat3, PolyVertex, Vec2};

use crate::{IoError, Result};

const MAX_VERTICES: usize = 1024;
const MAX_RESOLVED_VERTICES: usize = 1_000_000;
const LIMIT: f64 = 1.0e12;

fn error(message: &str) -> IoError {
    IoError::Format(format!("XCLIP: {message}"))
}

fn number(x: f64) -> bool {
    x.is_finite() && x.abs() <= LIMIT
}

fn entities(d: &Drawing) -> impl Iterator<Item = &Entity> {
    std::iter::once(&d.model)
        .chain(d.layouts.iter().map(|l| &l.entities))
        .chain(d.blocks.values().map(|b| &b.entities))
        .flat_map(|s| s.iter().map(AsRef::as_ref))
}

fn polygon(points: &[PolyVertex]) -> bool {
    if !(3..=MAX_VERTICES).contains(&points.len()) || points.iter().any(|v| !number(v.p.x) || !number(v.p.y) || v.bulge != 0.0) {
        return false;
    }
    // Same bounded simplicity rule as the XCLIP command. PolyClip alone cleans
    // duplicate edges and can accept self-crossings, which would change saved data.
    let edges: Vec<_> = points.iter().map(|v| v.p).zip(points.iter().map(|v| v.p).cycle().skip(1)).take(points.len()).collect();
    for (i, &(a, b)) in edges.iter().enumerate() {
        if a.near(b, 1e-9) {
            return false;
        }
        for (j, &(c, d)) in edges.iter().enumerate().skip(i + 1) {
            if j == i + 1 || (i == 0 && j == points.len() - 1) {
                continue;
            }
            let ab = cadcraft_geom::Line::new(a, b);
            let cd = cadcraft_geom::Line::new(c, d);
            if cadcraft_geom::line_line(&ab, &cd).is_some() || ab.dist(c) < 1e-9 || ab.dist(d) < 1e-9 || cd.dist(a) < 1e-9 || cd.dist(b) < 1e-9 {
                return false;
            }
        }
    }
    cadcraft_render::clip::PolyClip::new(&points.iter().map(|v| v.p).collect::<Vec<_>>()).is_some()
}

/// The generic DXF parser intentionally repairs malformed reals to zero. A clip
/// must not be silently reshaped by that recovery: check original ASCII numeric
/// tokens, and binary real values, before the generic raw-preservation conversion.
pub(crate) fn check_source(bytes: &[u8], tags: &[Tag]) -> Result<()> {
    let mut spatial = false;
    for t in tags {
        if t.code == 0 {
            spatial = t.str() == "SPATIAL_FILTER";
        }
        if spatial
            && let cadcraft_dxf::Value::Real(x) = t.value
            && !number(x)
        {
            return Err(error("nonfinite or out-of-range source number"));
        }
    }
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Ok(());
    }
    let mut lines = bytes.split(|b| *b == b'\n');
    spatial = false;
    while let Some(code) = lines.next() {
        if code.trim_ascii().is_empty() {
            continue;
        }
        let Some(value) = lines.next() else { break };
        let code = std::str::from_utf8(code.trim_ascii()).ok().and_then(|s| s.parse::<i32>().ok());
        let value = value.trim_ascii();
        if code == Some(0) {
            spatial = value == b"SPATIAL_FILTER";
            if value == b"EOF" {
                break;
            }
        }
        // Generic DXF integer recovery also accepts floating tokens and repairs
        // garbage to zero. In group 71 that would silently turn clipping OFF.
        if spatial && matches!(code, Some(70..=73)) && std::str::from_utf8(value).ok().and_then(|s| s.parse::<i64>().ok()).is_none() {
            return Err(error("invalid source boundary count or enabled/depth flag"));
        }
        if spatial && code.is_some_and(|c| cadcraft_dxf::kind_of(c) == cadcraft_dxf::Kind::Real) {
            let x = std::str::from_utf8(value).ok().and_then(|s| s.parse::<f64>().ok());
            if !x.is_some_and(number) {
                return Err(error("invalid, nonfinite or out-of-range source number"));
            }
        }
    }
    Ok(())
}

fn matrix(i: &Insert, d: &Drawing) -> Option<[f64; 12]> {
    let base = d.block(&i.block)?.base;
    let m = i.transform(base.xy()).inverse()?;
    if !number(i.scale.z) || i.scale.z == 0.0 {
        return None;
    }
    let zz = 1.0 / i.scale.z;
    let tz = base.z - i.insert.z * zz;
    let values = [m.a, m.c, 0.0, m.e, m.b, m.d, 0.0, m.f, 0.0, 0.0, zz, tz];
    values.iter().all(|x| number(*x)).then_some(values)
}

/// Validate the committed save view before any serializer or output storage is used.
/// Inspect every store, not just expanded/visible references.
pub(crate) fn check(d: &Drawing, version: Version) -> Result<()> {
    let committed = d.committed();
    for e in entities(&committed) {
        let EntityKind::Insert(i) = &e.kind else { continue };
        let Some(c) = &i.clip else { continue };
        if c.inverted {
            return Err(error("inverted XCLIP native saving is not supported yet; remove inversion or keep the drawing open without saving"));
        }
        if version < Version::R2000 {
            return Err(error(
                "normal XCLIP persistence currently supports DXF/DWG 2000 or later; the requested older version is refused to avoid losing clipping",
            ));
        }
        if !c.boundary.closed || !polygon(&c.boundary.vertices) || c.boundary.elevation != 0.0 || c.boundary.const_width != 0.0 {
            return Err(error("unsupported boundary: use a closed straight polygon of 3–1024 finite vertices within ±1e12"));
        }
        if c.front.into_iter().chain(c.back).any(|x| !number(x) || x < 0.0) {
            return Err(error("clip depths must be finite nonnegative distances within 1e12"));
        }
        if matrix(i, &committed).is_none() {
            return Err(error("reference has a missing block, singular transform or out-of-range matrix"));
        }
    }
    Ok(())
}

fn value(tags: &[RawTag], code: i32) -> Option<&str> {
    tags.iter().find(|t| t.code == code).map(|t| t.value.trim())
}

fn handle(tags: &[RawTag], code: i32) -> Option<Handle> {
    value(tags, code).and_then(Handle::parse_hex)
}

fn entry(tags: &[RawTag], name: &str) -> Option<Handle> {
    let mut key = None;
    for t in tags {
        match t.code {
            3 => key = Some(t.value.as_str()),
            350 | 360 if key.take().is_some_and(|k| k.eq_ignore_ascii_case(name)) => {
                return Handle::parse_hex(t.value.trim());
            }
            _ => {}
        }
    }
    None
}

fn push(tags: &mut Vec<RawTag>, code: i32, value: impl ToString) {
    tags.push(RawTag { code, value: value.to_string() });
}

fn remove_entry(tags: &mut Vec<RawTag>, name: &str) {
    let mut remove = false;
    tags.retain(|t| match t.code {
        3 => {
            remove = t.value.eq_ignore_ascii_case(name);
            !remove
        }
        350 | 360 => !std::mem::take(&mut remove),
        _ => true,
    });
}

fn dict(h: Handle, owner: Handle) -> ForeignObject {
    let mut tags = Vec::new();
    for (c, v) in [(5, h.hex()), (330, owner.hex()), (100, "AcDbDictionary".into()), (280, "1".into()), (281, "1".into())] {
        push(&mut tags, c, v);
    }
    ForeignObject { handle: h, kind: "DICTIONARY".into(), tags, native_dwg: None }
}

/// Merge native clipping into the existing foreign graph, reusing extension dictionaries.
/// The low-level infallible serializer assumes `check` was called by checked save APIs.
pub(crate) fn finish(tags: &mut Vec<Tag>, d: &Drawing) {
    if !entities(d).any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.clip.is_some()))
        && !d.foreign.objects.iter().any(|o| o.kind == "SPATIAL_FILTER")
    {
        crate::dxf_raw::finish(tags, d);
        return;
    }
    let mut saved = d.clone();
    let mut f = (*d.foreign).clone();
    let mut index: HashMap<Handle, usize> = f.objects.iter().enumerate().map(|(n, o)| (o.handle, n)).collect();
    let mut used: HashSet<Handle> =
        entities(d).map(|e| e.handle).chain(f.objects.iter().map(|o| o.handle)).chain(f.targets.keys().copied()).collect();
    let mut next = 1u64;
    let mut allocate = || {
        // At most the number of existing handles plus one probes; no input-sized range scan.
        for _ in 0..=used.len() {
            let h = Handle(next);
            next = next.saturating_add(1);
            if used.insert(h) {
                return Some(h);
            }
        }
        None
    };
    let mut obsolete = HashSet::new();
    for e in entities(d) {
        let EntityKind::Insert(i) = &e.kind else { continue };
        let c = i.clip.as_ref().filter(|c| !c.inverted && polygon(&c.boundary.vertices));
        let old_xd = f.entities.get(&e.handle).and_then(|x| x.xdict);
        if c.is_none() && old_xd.is_none() {
            continue;
        }
        let xd = match old_xd {
            Some(h) if index.contains_key(&h) => h,
            _ if c.is_some() => {
                let Some(h) = allocate() else { continue };
                index.insert(h, f.objects.len());
                f.objects.push(dict(h, e.handle));
                f.entities.entry(e.handle).or_default().xdict = Some(h);
                h
            }
            _ => continue,
        };
        let old_filter = index.get(&xd).and_then(|n| f.objects.get(*n)).and_then(|o| entry(&o.tags, "ACAD_FILTER"));
        let filters = match old_filter {
            Some(h) if index.contains_key(&h) => h,
            _ if c.is_some() => {
                let Some(h) = allocate() else { continue };
                if let Some(o) = index.get(&xd).and_then(|n| f.objects.get_mut(*n)) {
                    remove_entry(&mut o.tags, "ACAD_FILTER");
                    push(&mut o.tags, 3, "ACAD_FILTER");
                    push(&mut o.tags, 360, h.hex());
                }
                index.insert(h, f.objects.len());
                f.objects.push(dict(h, xd));
                h
            }
            _ => continue,
        };
        if let Some(o) = index.get(&filters).and_then(|n| f.objects.get_mut(*n)) {
            if let Some(h) = entry(&o.tags, "SPATIAL") {
                obsolete.insert(h);
            }
            remove_entry(&mut o.tags, "SPATIAL");
        }
        let Some(c) = c else { continue };
        let Some(m) = matrix(i, d) else { continue };
        let Some(h) = allocate() else { continue };
        if let Some(o) = index.get(&filters).and_then(|n| f.objects.get_mut(*n)) {
            push(&mut o.tags, 3, "SPATIAL");
            push(&mut o.tags, 360, h.hex());
        }
        let mut body = Vec::new();
        for (code, v) in [
            (5, h.hex()),
            (102, "{ACAD_REACTORS".into()),
            (330, filters.hex()),
            (102, "}".into()),
            (330, filters.hex()),
            (100, "AcDbFilter".into()),
            (100, "AcDbSpatialFilter".into()),
        ] {
            push(&mut body, code, v);
        }
        push(&mut body, 70, c.boundary.vertices.len());
        for v in &c.boundary.vertices {
            push(&mut body, 10, v.p.x);
            push(&mut body, 20, v.p.y);
        }
        for (code, x) in [(210, 0), (220, 0), (230, 1), (11, 0), (21, 0), (31, 0), (71, i32::from(c.on)), (72, i32::from(c.front.is_some()))] {
            push(&mut body, code, x);
        }
        if let Some(x) = c.front {
            push(&mut body, 40, x);
        }
        push(&mut body, 73, i32::from(c.back.is_some()));
        if let Some(x) = c.back {
            push(&mut body, 41, x);
        }
        // Boundary coordinates ARE block-definition coordinates. Both maps take WCS
        // into that same frame, so inverse_insert * inverse(clip_frame) is identity.
        // Recompute both on save after moving/rotating/scaling a reference.
        for x in m.into_iter().chain(m) {
            push(&mut body, 40, x);
        }
        f.objects.push(ForeignObject { handle: h, kind: "SPATIAL_FILTER".into(), tags: body, native_dwg: None });
    }
    // Remove the replaced filter and its owned extension objects, but never unrelated
    // entries on ACAD_FILTER or the INSERT's extension dictionary.
    for _ in 0..64 {
        let old_len = obsolete.len();
        for o in &f.objects {
            if handle(&o.tags, 330).is_some_and(|h| obsolete.contains(&h)) {
                obsolete.insert(o.handle);
            }
        }
        if old_len == obsolete.len() {
            break;
        }
    }
    f.objects.retain(|o| !obsolete.contains(&o.handle));
    saved.foreign = Arc::new(f);
    crate::dxf_raw::finish(tags, &saved);
}

fn real(tags: &[RawTag], code: i32, default: f64) -> Result<f64> {
    let x = match value(tags, code) {
        None => default,
        Some(s) => s.parse::<f64>().map_err(|_| error("invalid numeric group"))?,
    };
    if number(x) { Ok(x) } else { Err(error("nonfinite or out-of-range numeric group")) }
}

fn planar(values: &[f64]) -> Result<Mat3> {
    let [a, c, xz, e, b, d, yz, f, zx, zy, zz, _tz] = values else { return Err(error("expected two complete 12-value matrices")) };
    if *xz != 0.0 || *yz != 0.0 || *zx != 0.0 || *zy != 0.0 || *zz == 0.0 {
        return Err(error("tilted or singular clipping matrices are not supported"));
    }
    let m = Mat3 { a: *a, b: *b, c: *c, d: *d, e: *e, f: *f };
    if m.inverse().is_none() { Err(error("singular clipping matrix")) } else { Ok(m) }
}

fn parse(o: &ForeignObject) -> Result<InsertClip> {
    let tags = &o.tags;
    if o.kind != "SPATIAL_FILTER" {
        return Err(error("SPATIAL dictionary entry is not a SPATIAL_FILTER"));
    }
    if real(tags, 210, 0.0)? != 0.0 || real(tags, 220, 0.0)? != 0.0 || real(tags, 230, 1.0)? != 1.0 {
        return Err(error("only XY clipping planes are supported"));
    }
    if real(tags, 11, 0.0)? != 0.0 || real(tags, 21, 0.0)? != 0.0 || real(tags, 31, 0.0)? != 0.0 {
        return Err(error("nonzero clipping-plane origins are not supported"));
    }
    let count = value(tags, 70)
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (2..=MAX_VERTICES).contains(n))
        .ok_or_else(|| error("boundary count must be 2–1024"))?;
    let xs: Vec<_> = tags.iter().filter(|t| t.code == 10).take(MAX_VERTICES + 1).collect();
    let ys: Vec<_> = tags.iter().filter(|t| t.code == 20).take(MAX_VERTICES + 1).collect();
    if xs.len() != count || ys.len() != count {
        return Err(error("boundary count does not match coordinate groups"));
    }
    let mut points = Vec::with_capacity(count.max(4));
    for (x, y) in xs.iter().zip(&ys) {
        let x = x.value.parse::<f64>().map_err(|_| error("invalid boundary coordinate"))?;
        let y = y.value.parse::<f64>().map_err(|_| error("invalid boundary coordinate"))?;
        if !number(x) || !number(y) {
            return Err(error("nonfinite or out-of-range boundary"));
        }
        points.push(Vec2::new(x, y));
    }
    if let [a, b] = points.as_slice() {
        points = vec![*a, Vec2::new(b.x, a.y), *b, Vec2::new(a.x, b.y)];
    }
    let flag = |code| -> Result<bool> {
        match value(tags, code).unwrap_or("0") {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(error("invalid enabled/depth flag")),
        }
    };
    let front_on = flag(72)?;
    let back_on = flag(73)?;
    let values: Vec<f64> = tags
        .iter()
        .filter(|t| t.code == 40)
        .take(26)
        .map(|t| t.value.parse::<f64>().map_err(|_| error("invalid matrix number")))
        .collect::<Result<_>>()?;
    let offset = usize::from(front_on);
    if values.len() != 24 + offset || values.iter().any(|x| !number(*x)) {
        return Err(error("expected finite, bounded front distance and two complete matrices"));
    }
    let first = values.get(offset..offset + 12).ok_or_else(|| error("missing inverse INSERT matrix"))?;
    let second = values.get(offset + 12..).ok_or_else(|| error("missing boundary matrix"))?;
    let inverse_insert = planar(first)?;
    let clip_frame = planar(second)?;
    let m = if first == second {
        Mat3::IDENTITY
    } else {
        let inv = clip_frame.inverse().ok_or_else(|| error("singular clipping matrix"))?;
        inverse_insert.then_before(inv)
    };
    let vertices: Vec<_> = points.into_iter().map(|p| PolyVertex::new(m.apply(p))).collect();
    if !polygon(&vertices) {
        return Err(error("invalid transformed clipping polygon"));
    }
    let front = if front_on { values.first().copied() } else { None };
    let back = if back_on { Some(real(tags, 41, -1.0)?) } else { None };
    if front.into_iter().chain(back).any(|x| x < 0.0) {
        return Err(error("clip depths must be nonnegative"));
    }
    Ok(InsertClip {
        boundary: LwPolyline { vertices, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false },
        on: flag(71)?,
        inverted: false,
        front,
        back,
    })
}

/// Resolve only reachable native graphs retained by dxf_raw, before exposing a drawing.
/// Unsupported inversion/3D/malformed clips fail closed instead of showing the wrong side.
pub(crate) fn resolve(d: &mut Drawing) -> Result<()> {
    let f = &d.foreign;
    let objects: HashMap<Handle, &ForeignObject> = f.objects.iter().map(|o| (o.handle, o)).collect();
    let owners: HashSet<Handle> = f.objects.iter().filter_map(|o| handle(&o.tags, 330)).collect();
    let mut clips = HashMap::new();
    let mut budget = MAX_RESOLVED_VERTICES;
    for e in entities(d) {
        if !matches!(e.kind, EntityKind::Insert(_)) {
            continue;
        }
        let Some(xd) = f.entities.get(&e.handle).and_then(|x| x.xdict).and_then(|h| objects.get(&h)) else { continue };
        let Some(fh) = entry(&xd.tags, "ACAD_FILTER") else { continue };
        let filters = objects.get(&fh).ok_or_else(|| error("missing ACAD_FILTER dictionary"))?;
        let Some(sh) = entry(&filters.tags, "SPATIAL") else { continue };
        let spatial = objects.get(&sh).ok_or_else(|| error("missing SPATIAL_FILTER"))?;
        // Inverted representation is deliberately excluded. A spatial filter with any
        // extension graph cannot safely be interpreted as an ordinary polygon until its
        // round-trip/inversion payload is implemented. Do not guess a group-290 flag.
        if spatial.tags.iter().any(|t| t.code == 102 && t.value.contains("ACAD_XDICTIONARY")) || owners.contains(&sh) {
            return Err(error("inverted XCLIP or extended SPATIAL_FILTER is not supported for import"));
        }
        let clip = parse(spatial)?;
        budget = budget.checked_sub(clip.boundary.vertices.len()).ok_or_else(|| error("resolved boundary budget exceeded"))?;
        clips.insert(e.handle, clip);
    }
    fill(&mut d.model, &clips);
    for l in &mut d.layouts {
        fill(&mut l.entities, &clips);
    }
    for b in d.blocks.values_mut() {
        if b.entities.iter().any(|e| clips.contains_key(&e.handle)) {
            fill(&mut Arc::make_mut(b).entities, &clips);
        }
    }
    Ok(())
}

fn fill(store: &mut EntityStore, clips: &HashMap<Handle, InsertClip>) {
    let handles: Vec<_> = store.iter().filter(|e| clips.contains_key(&e.handle)).map(|e| e.handle).collect();
    for h in handles {
        store.modify(h, |e| {
            if let EntityKind::Insert(i) = &mut e.kind {
                i.clip = clips.get(&h).cloned();
            }
        });
    }
}

//! Native XCLIP acceptance: actual serialized bytes must retain the visible boundary.
//! Synthetic geometry only; no reference-application drawing or private XDATA encoding.
use std::sync::Arc;

use cadcraft_doc::{Block, Common, Drawing, Entity, EntityKind, Handle, Insert, InsertClip, Line, LwPolyline, Space};
use cadcraft_geom::{PolyVertex, Vec2, Vec3};
use cadcraft_render::{Kind, Options, build};

fn drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    let mut block = Block::new("CLIPPED");
    block.base = Vec3::new(10.0, 20.0, 0.0);
    for (h, x) in [(1, 12.0), (2, 30.0)] {
        block.entities.push(Entity::new(Handle(h), EntityKind::Line(Line { a: Vec3::new(x, 22.0, 0.0), b: Vec3::new(x + 1.0, 23.0, 0.0) })));
    }
    d.blocks.insert(block.name.clone(), Arc::new(block));
    let boundary = LwPolyline {
        vertices: [(11.0, 21.0), (16.0, 21.0), (16.0, 26.0), (11.0, 26.0)].into_iter().map(|(x, y)| PolyVertex::new(Vec2::new(x, y))).collect(),
        closed: true,
        const_width: 0.0,
        elevation: 0.0,
        plinegen: false,
    };
    d.add(
        &Space::Model,
        Common::default(),
        EntityKind::Insert(Insert {
            block: "CLIPPED".into(),
            insert: Vec3::new(100.0, 200.0, 0.0),
            scale: Vec3::new(2.0, 3.0, 1.0),
            rotation: 0.4,
            attribs: vec![],
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: Some(InsertClip { boundary, on: true, inverted: false, front: Some(3.0), back: Some(2.0) }),
        }),
    )
    .unwrap();
    d
}

fn line_points(d: &Drawing) -> Vec<Vec<Vec2>> {
    let list = build(d, &Space::Model, &Options::default());
    list.prims.iter().filter(|p| p.kind == Kind::Polyline).map(|p| list.points(p).to_vec()).collect()
}

fn reopen_preserves_clip(name: &str) {
    let d = drawing();
    let expected = line_points(&d);
    assert_eq!(expected.len(), 1, "fixture must really hide the second line before save");
    let bytes = cadcraft_io::write(&d, name).unwrap();
    let reopened = cadcraft_io::read(&bytes, name).unwrap();
    let actual = line_points(&reopened);
    assert_eq!(actual.len(), expected.len(), "{name}: reopening must not expose the clipped-away line");
    for (a, b) in actual.iter().flatten().zip(expected.iter().flatten()) {
        assert!(a.near(*b, 1e-8), "{name}: transformed visible geometry changed: {a:?} != {b:?}");
    }
    let before = d.model.iter().find_map(|e| match &e.kind {
        EntityKind::Insert(i) => i.clip.as_ref(),
        _ => None,
    });
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Insert(i) => i.clip.as_ref(),
        _ => None,
    });
    assert_eq!(after, before, "{name}: boundary and enabled/depth metadata must survive native persistence");
}

/// Codec capability probe, not evidence of native inverted-clip interoperability.
/// In particular an arbitrary XRECORD is not a replacement for a verified inverted
/// SPATIAL_FILTER representation.
#[test]
fn locked_acadrust_codec_keeps_spatial_filter_fields_and_owned_dictionary() {
    use acadrust::objects::{Dictionary, ObjectType, SpatialFilter, XRecord};
    use acadrust::types::{Handle as NativeHandle, Matrix4, Vector2, Vector3};
    use std::io::Cursor;

    let mut d = drawing();
    let owner = NativeHandle::new(d.model.iter().next().unwrap().handle.0);
    // This is a codec-only probe: do not also author a second native clip graph.
    let h = d.model.iter().next().unwrap().handle;
    d.model.modify(h, |e| {
        if let EntityKind::Insert(i) = &mut e.kind {
            i.clip = None;
        }
    });
    let mut native = acadrust::DxfReader::from_reader(Cursor::new(cadcraft_io::write_dxf(&d).into_bytes())).unwrap().read().unwrap();
    let [xd, filters, spatial, spatial_xd, record] = [0xF00001, 0xF00002, 0xF00003, 0xF00004, 0xF00005].map(NativeHandle::new);
    for (handle, parent, name, child) in
        [(xd, owner, "ACAD_FILTER", filters), (filters, xd, "SPATIAL", spatial), (spatial_xd, spatial, "CODEC_PROBE", record)]
    {
        let mut dict = Dictionary::new();
        dict.handle = handle;
        dict.owner = parent;
        dict.entries.push((name.into(), child));
        native.objects.insert(handle, ObjectType::Dictionary(dict));
    }
    // INSERT has a public typed extension-dictionary pointer; set it explicitly.
    // Object extension dictionaries (the filter below) use ownership inference;
    // CadDocument::xdic_by_handle is private in the locked codec.
    native.get_entity_mut(owner).unwrap().common_mut().xdictionary_handle = Some(xd);
    let mut sf = SpatialFilter::new();
    sf.handle = spatial;
    sf.owner = filters;
    sf.boundary_points = vec![Vector2::new(11.0, 21.0), Vector2::new(16.0, 26.0)];
    sf.normal = Vector3::new(0.0, 0.0, 1.0);
    sf.origin = Vector3::new(4.0, 5.0, 0.0);
    sf.display_enabled = false;
    sf.front_clip = Some(3.0);
    sf.back_clip = Some(2.0);
    sf.inverse_block_transform = Matrix4::identity();
    sf.inverse_block_transform.m[0][0] = 0.5;
    sf.inverse_block_transform.m[0][3] = -50.0;
    sf.clip_bound_transform = Matrix4::identity();
    sf.clip_bound_transform.m[1][3] = 7.0;
    native.objects.insert(spatial, ObjectType::SpatialFilter(sf.clone()));
    let mut xrec = XRecord::new();
    xrec.handle = record;
    xrec.owner = spatial_xd;
    xrec.add_string(1, "original synthetic codec probe");
    native.objects.insert(record, ObjectType::XRecord(xrec));

    let bytes = acadrust::DwgWriter::write_to_vec(&native).unwrap();
    assert!(cadcraft_dwg::is_dwg(&bytes));
    let unsupported = cadcraft_io::read(&bytes, "extended.dwg").unwrap_err().to_string();
    assert!(unsupported.contains("extended SPATIAL_FILTER"), "{unsupported}");
    let back = acadrust::DwgReader::from_stream(Cursor::new(bytes)).read().unwrap();
    let ObjectType::SpatialFilter(actual) = back.objects.get(&spatial).unwrap() else { panic!("spatial filter missing") };
    assert_eq!(actual, &sf, "native boundary, origin, flags, distances and both matrices");
    assert_eq!(back.extension_dictionary_handle(owner), Some(xd));
    assert_eq!(back.extension_dictionary_handle(spatial), Some(spatial_xd));
    for (handle, parent, name, child) in
        [(xd, owner, "ACAD_FILTER", filters), (filters, xd, "SPATIAL", spatial), (spatial_xd, spatial, "CODEC_PROBE", record)]
    {
        let ObjectType::Dictionary(dict) = back.objects.get(&handle).unwrap() else { panic!("dictionary missing") };
        assert_eq!(dict.owner, parent);
        assert_eq!(dict.entries, vec![(name.to_string(), child)]);
    }
    let ObjectType::XRecord(xrec) = back.objects.get(&record).unwrap() else { panic!("owned record missing") };
    assert_eq!(xrec.owner, spatial_xd);
    assert_eq!(xrec.entries.len(), 1);
}

#[test]
fn checked_saves_refuse_inverted_xclip_and_r12_without_mutation() {
    let mut d = drawing();
    let h = d.model.iter().next().unwrap().handle;
    d.model.modify(h, |e| {
        if let EntityKind::Insert(i) = &mut e.kind {
            i.clip.as_mut().unwrap().inverted = true;
        }
    });
    let before = d.clone();
    for name in ["clip.dxf", "clip.dwg", "clip.dwt"] {
        for result in [
            cadcraft_io::write(&d, name),
            cadcraft_io::write_with(&d, name, &cadcraft_io::SaveOptions::default()),
            cadcraft_io::write_framed(&d, name, None),
        ] {
            let error = result.expect_err("inverted native save must refuse").to_string();
            assert!(error.contains("inverted XCLIP"), "{name}: {error}");
        }
    }
    assert_eq!(d.model, before.model);
    let normal = drawing();
    let error = cadcraft_io::write_with(&normal, "clip.dxf", &cadcraft_io::SaveOptions { version: Some(cadcraft_io::Version::R12), binary: false })
        .unwrap_err()
        .to_string();
    assert!(error.contains("XCLIP"));
}

#[test]
fn transformed_xclip_survives_actual_dxf_bytes() {
    reopen_preserves_clip("xclip.dxf");
}

#[test]
fn transformed_xclip_survives_actual_dwg_bytes() {
    reopen_preserves_clip("xclip.dwg");
}

fn clip(d: &Drawing) -> &InsertClip {
    d.model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Insert(i) => i.clip.as_ref(),
            _ => None,
        })
        .unwrap()
}

fn edit_spatial(edit: impl FnOnce(&mut Vec<cadcraft_dxf::Tag>)) -> Vec<u8> {
    let bytes = cadcraft_io::write(&drawing(), "clip.dxf").unwrap();
    let mut tags = cadcraft_dxf::parse(&bytes).unwrap();
    let start = tags.iter().position(|t| t.code == 0 && t.str() == "SPATIAL_FILTER").unwrap();
    let end = start + 1 + tags[start + 1..].iter().position(|t| t.code == 0).unwrap();
    let mut body = tags[start..end].to_vec();
    edit(&mut body);
    tags.splice(start..end, body);
    cadcraft_dxf::write_ascii(&tags).into_bytes()
}

#[test]
fn malformed_integer_source_flags_are_not_repaired_into_unclipped_geometry() {
    use cadcraft_dxf::Tag;
    for (code, value) in [(71, "garbage"), (71, "NaN"), (71, "0.5"), (70, "4.5"), (72, "1.5"), (73, "1.5")] {
        let bytes = edit_spatial(|t| {
            let at = t.iter().position(|t| t.code == code).unwrap();
            t[at] = Tag::s(code, value);
        });
        let result = cadcraft_io::read(&bytes, "bad-flags.dxf");
        assert!(result.is_err(), "source group {code} value {value:?} must not be silently repaired");
        assert!(result.unwrap_err().to_string().contains("XCLIP"));
    }
}

#[test]
fn native_two_corner_and_different_column_major_matrices_are_resolved() {
    use cadcraft_dxf::Tag;
    // Literal native groups, not generated by the implementation's matrix encoder.
    // Matrix 1 maps WCS -> block: x' = 2x+10, y' = 3y+20.
    // Matrix 2 maps WCS -> boundary: x' = x+4, y' = y+5.
    let bytes = edit_spatial(|t| {
        t.retain(|t| !matches!(t.code, 10 | 20 | 40 | 41 | 70 | 72 | 73));
        t.extend([Tag::i(70, 2), Tag::f(10, 4.0), Tag::f(20, 5.0), Tag::f(10, 6.0), Tag::f(20, 7.0), Tag::i(72, 0), Tag::i(73, 0)]);
        t.extend([2., 0., 0., 10., 0., 3., 0., 20., 0., 0., 1., 0., 1., 0., 0., 4., 0., 1., 0., 5., 0., 0., 1., 0.].map(|x| Tag::f(40, x)));
    });
    let d = cadcraft_io::read(&bytes, "literal.dxf").unwrap();
    let actual: Vec<_> = clip(&d).boundary.vertices.iter().map(|v| v.p).collect();
    assert_eq!(actual, vec![Vec2::new(10., 20.), Vec2::new(14., 20.), Vec2::new(14., 26.), Vec2::new(10., 26.)]);
    assert_eq!(clip(&d).front, None);
    assert_eq!(clip(&d).back, None);
}

#[test]
fn hostile_boundaries_and_matrices_refuse_instead_of_silently_unclipping() {
    use cadcraft_dxf::Tag;
    for (code, value) in [(70, "1025"), (70, "-1"), (10, "NaN"), (20, "1e13"), (40, "inf"), (40, "1e13"), (72, "2")] {
        let bytes = edit_spatial(|t| {
            let at = t.iter().position(|t| t.code == code).unwrap();
            t[at] = Tag::s(code, value);
        });
        let error = cadcraft_io::read(&bytes, "hostile.dxf").unwrap_err().to_string();
        assert!(error.contains("XCLIP"), "{code} {value}: {error}");
    }
    for malformed in [vec![(0., 0.), (4., 0.), (4., 0.), (0., 4.)], vec![(0., 0.), (5., 5.), (0., 5.), (4., 0.)]] {
        let mut d = drawing();
        let h = d.model.iter().next().unwrap().handle;
        d.model.modify(h, |e| {
            if let EntityKind::Insert(i) = &mut e.kind {
                i.clip.as_mut().unwrap().boundary.vertices = malformed.iter().map(|&(x, y)| PolyVertex::new(Vec2::new(x, y))).collect();
            }
        });
        assert!(cadcraft_io::write(&d, "invalid.dxf").is_err(), "invalid polygon must refuse");
    }
}

#[test]
fn singular_truncated_tilted_and_binary_nonfinite_sources_fail_closed() {
    use cadcraft_dxf::Tag;
    for mode in 0..4 {
        let bytes = edit_spatial(|t| match mode {
            0 => {
                let at = t.iter().rposition(|t| t.code == 40).unwrap();
                t.remove(at);
            }
            1 => {
                for t in t.iter_mut().filter(|t| t.code == 40).skip(1).take(12) {
                    *t = Tag::f(40, 0.);
                }
            }
            2 => {
                let at = t.iter().position(|t| t.code == 210).unwrap();
                t[at] = Tag::f(210, 1.);
            }
            _ => {
                let at = t.iter().position(|t| t.code == 11).unwrap();
                t[at] = Tag::f(11, 7.);
            }
        });
        assert!(cadcraft_io::read(&bytes, "bad.dxf").unwrap_err().to_string().contains("XCLIP"));
    }
    let mut bytes = cadcraft_io::write_with(&drawing(), "clip.dxf", &cadcraft_io::SaveOptions { binary: true, ..Default::default() }).unwrap();
    let sf = bytes.windows(b"SPATIAL_FILTER".len()).rposition(|w| w == b"SPATIAL_FILTER").unwrap();
    let front: Vec<_> = 40i16.to_le_bytes().into_iter().chain(3f64.to_le_bytes()).collect();
    let at = sf + bytes[sf..].windows(front.len()).position(|w| w == front.as_slice()).unwrap() + 2;
    bytes[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    assert!(cadcraft_io::read(&bytes, "bad.dxf").unwrap_err().to_string().contains("XCLIP"));
}

#[test]
fn extended_or_inverted_source_is_not_applied_as_normal_clip() {
    use cadcraft_dxf::Tag;
    let bytes = edit_spatial(|t| {
        t.splice(2..2, [Tag::s(102, "{ACAD_XDICTIONARY"), Tag::s(360, "F00000"), Tag::s(102, "}")]);
    });
    let error = cadcraft_io::read(&bytes, "inverted.dxf").unwrap_err().to_string();
    assert!(error.contains("inverted XCLIP"), "{error}");
}

#[test]
fn authored_native_graph_and_column_major_inverse_are_not_private_metadata() {
    use acadrust::{
        DxfReader,
        objects::ObjectType,
        types::{Handle as H, Vector3},
    };
    let d = drawing();
    let h = d.model.iter().next().unwrap().handle;
    let bytes = cadcraft_io::write(&d, "clip.dxf").unwrap();
    let native = DxfReader::from_reader(std::io::Cursor::new(bytes.clone())).unwrap().read().unwrap();
    let xd = native.extension_dictionary_handle(H::new(h.0)).unwrap();
    let ObjectType::Dictionary(xdict) = native.objects.get(&xd).unwrap() else { panic!("extension dictionary missing") };
    let filters = xdict.entries.iter().find(|(k, _)| k == "ACAD_FILTER").unwrap().1;
    let ObjectType::Dictionary(filter_dict) = native.objects.get(&filters).unwrap() else { panic!("filter dictionary missing") };
    let spatial = filter_dict.entries.iter().find(|(k, _)| k == "SPATIAL").unwrap().1;
    let ObjectType::SpatialFilter(sf) = native.objects.get(&spatial).unwrap() else { panic!("native spatial filter missing") };
    assert_eq!(xdict.owner, H::new(h.0));
    assert_eq!(filter_dict.owner, xd);
    assert_eq!(sf.owner, filters);
    assert_eq!(sf.inverse_block_transform, sf.clip_bound_transform);
    let EntityKind::Insert(i) = &d.model.iter().next().unwrap().kind else { unreachable!() };
    let block = d.block(&i.block).unwrap();
    let p = Vec2::new(12., 22.);
    let w = i.transform(block.base.xy()).apply(p);
    let b = sf.inverse_block_transform.transform_point(Vector3::new(w.x, w.y, 0.));
    assert!(Vec2::new(b.x, b.y).near(p, 1e-10));
    let tags = cadcraft_dxf::parse(&bytes).unwrap();
    assert!(
        tags.windows(2).any(|w| w[0].code == 0 && w[0].str() == "CLASS" && w[1].code == 1 && w[1].str() == "SPATIAL_FILTER"),
        "native object must have its CLASS declaration"
    );
    let start = tags.iter().position(|t| t.code == 0 && t.str() == "SPATIAL_FILTER").unwrap();
    let body: Vec<_> = tags[start + 1..].iter().take_while(|t| t.code != 0).collect();
    assert!(body.iter().any(|t| t.code == 102 && t.str() == "{ACAD_REACTORS"), "official native graph includes its owning dictionary reactor");
    assert!(!body.iter().any(|t| t.code >= 1000 || t.code == 290));
}

#[test]
fn instances_nested_blocks_and_paper_space_keep_independent_clips() {
    let mut d = drawing();
    let EntityKind::Insert(mut i) = d.model.iter().next().unwrap().kind.clone() else { unreachable!() };
    i.clip = None;
    i.insert.x += 100.;
    d.add(&Space::Model, Common::default(), EntityKind::Insert(i.clone())).unwrap();
    i.clip = Some(clip(&d).clone());
    i.clip.as_mut().unwrap().on = false;
    let nested_handle = d.new_handle();
    let mut wrapper = Block::new("WRAPPER");
    wrapper.base = Vec3::new(-2., 7., 0.);
    wrapper.entities.push(Entity::new(nested_handle, EntityKind::Insert(i.clone())));
    d.blocks.insert(wrapper.name.clone(), Arc::new(wrapper));
    i.block = "WRAPPER".into();
    i.clip = None;
    d.add(&Space::Model, Common::default(), EntityKind::Insert(i.clone())).unwrap();
    i.block = "CLIPPED".into();
    i.clip = Some(clip(&d).clone());
    d.layouts.push(cadcraft_doc::Layout::new("XCLIP_PAPER", 9));
    d.add(&Space::Paper("XCLIP_PAPER".into()), Common::default(), EntityKind::Insert(i)).unwrap();
    let expected = line_points(&d);
    for name in ["clip.dxf", "clip.dwg"] {
        let reopened = cadcraft_io::read(&cadcraft_io::write(&d, name).unwrap(), name).unwrap();
        let actual = line_points(&reopened);
        assert_eq!(actual.len(), expected.len(), "{name}");
        for (a, b) in actual.iter().zip(&expected) {
            assert_eq!(a.len(), b.len());
            assert!(a.iter().zip(b).all(|(a, b)| a.near(*b, 1e-8)), "{name}");
        }
        assert_eq!(reopened.foreign.objects.iter().filter(|o| o.kind == "SPATIAL_FILTER").count(), 3);
        assert!(
            !reopened
                .block("WRAPPER")
                .unwrap()
                .entities
                .iter()
                .find_map(|e| match &e.kind {
                    EntityKind::Insert(i) => i.clip.as_ref(),
                    _ => None,
                })
                .unwrap()
                .on
        );
        assert!(
            reopened
                .layouts
                .iter()
                .find(|l| l.name == "XCLIP_PAPER")
                .unwrap()
                .entities
                .iter()
                .any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.clip.is_some()))
        );
    }
    // The same preflight must cover unsupported clips hidden inside block/layout stores.
    for store in 0..2 {
        let mut invalid = d.clone();
        if store == 0 {
            Arc::make_mut(invalid.blocks.get_mut("WRAPPER").unwrap()).entities.modify(nested_handle, |e| {
                if let EntityKind::Insert(i) = &mut e.kind {
                    i.clip.as_mut().unwrap().inverted = true;
                }
            });
        } else {
            let layout = invalid.layouts.iter_mut().find(|l| l.name == "XCLIP_PAPER").unwrap();
            let h = layout.entities.iter().next().unwrap().handle;
            layout.entities.modify(h, |e| {
                if let EntityKind::Insert(i) = &mut e.kind {
                    i.clip.as_mut().unwrap().inverted = true;
                }
            });
        }
        for name in ["clip.dxf", "clip.dwg", "clip.dwt"] {
            assert!(cadcraft_io::write(&invalid, name).unwrap_err().to_string().contains("inverted XCLIP"));
        }
    }
}

#[test]
fn existing_extension_dictionary_and_other_filter_entries_survive_reauthoring() {
    use acadrust::{
        DxfReader, DxfWriter,
        objects::{ObjectType, XRecord},
        types::Handle as H,
    };
    let bytes = cadcraft_io::write(&drawing(), "clip.dxf").unwrap();
    let mut native = DxfReader::from_reader(std::io::Cursor::new(bytes)).unwrap().read().unwrap();
    let owner = H::new(drawing().model.iter().next().unwrap().handle.0);
    let xd = native.extension_dictionary_handle(owner).unwrap();
    let ObjectType::Dictionary(dict) = native.objects.get(&xd).unwrap() else { unreachable!() };
    let filters = dict.entries.iter().find(|(k, _)| k == "ACAD_FILTER").unwrap().1;
    for (parent, key, handle) in [(xd, "OTHER_APP", H::new(0xF00000)), (filters, "OTHER_FILTER", H::new(0xF00001))] {
        let mut record = XRecord::new();
        record.handle = handle;
        record.owner = parent;
        record.add_string(1, key);
        native.objects.insert(handle, ObjectType::XRecord(record));
        let ObjectType::Dictionary(dict) = native.objects.get_mut(&parent).unwrap() else { unreachable!() };
        dict.entries.push((key.into(), handle));
    }
    let source = DxfWriter::new(&native).write_to_vec().unwrap();
    let mut d = cadcraft_io::read(&source, "clip.dxf").unwrap();
    for delete in [false, true] {
        if delete {
            let h = d.model.iter().next().unwrap().handle;
            d.model.modify(h, |e| {
                if let EntityKind::Insert(i) = &mut e.kind {
                    i.clip = None;
                }
            });
        }
        for name in ["clip.dxf", "clip.dwg"] {
            for _ in 0..3 {
                d = cadcraft_io::read(&cadcraft_io::write(&d, name).unwrap(), name).unwrap();
                let records: Vec<_> = d.foreign.objects.iter().filter(|o| o.kind == "XRECORD").collect();
                for key in ["OTHER_APP", "OTHER_FILTER"] {
                    assert_eq!(records.iter().filter(|o| o.tags.iter().any(|t| t.code == 1 && t.value == key)).count(), 1);
                }
                let sf_count = d.foreign.objects.iter().filter(|o| o.kind == "SPATIAL_FILTER").count();
                assert_eq!(sf_count, usize::from(!delete));
                let dict = d.foreign.entities.get(&d.model.iter().next().unwrap().handle).unwrap().xdict.unwrap();
                assert_eq!(d.foreign.objects.iter().filter(|o| o.handle == dict).count(), 1);
            }
        }
    }
}

#[test]
fn binary_dxf_dwg_versions_and_templates_preserve_normal_clip() {
    use cadcraft_io::{SaveOptions, Version};
    let d = drawing();
    for version in [Version::R2000, Version::R2004, Version::R2007, Version::R2010, Version::R2013, Version::R2018] {
        for (name, binary) in [("clip.dxf", false), ("clip.dxf", true), ("clip.dwg", false), ("clip.dwt", false)] {
            let bytes = cadcraft_io::write_with(&d, name, &SaveOptions { version: Some(version), binary }).unwrap();
            let reopened = cadcraft_io::read(&bytes, name).unwrap();
            assert_eq!(clip(&reopened), clip(&d), "{version:?} {name} binary={binary}");
            assert_eq!(line_points(&reopened).len(), 1);
        }
    }
}

#[test]
fn on_off_depth_delete_and_repeated_saves_have_no_stale_filter() {
    let mut d = drawing();
    for name in ["clip.dxf", "clip.dwg"] {
        for (on, front, back) in [(false, None, Some(2.)), (true, Some(3.), None), (true, None, None)] {
            let h = d.model.iter().next().unwrap().handle;
            d.model.modify(h, |e| {
                if let EntityKind::Insert(i) = &mut e.kind {
                    let c = i.clip.as_mut().unwrap();
                    c.on = on;
                    c.front = front;
                    c.back = back;
                }
            });
            for _ in 0..3 {
                let expected = clip(&d).clone();
                d = cadcraft_io::read(&cadcraft_io::write(&d, name).unwrap(), name).unwrap();
                assert_eq!(clip(&d), &expected);
                assert_eq!(d.foreign.objects.iter().filter(|o| o.kind == "SPATIAL_FILTER").count(), 1);
                assert_eq!(line_points(&d).len(), if on { 1 } else { 2 });
            }
        }
    }
    let h = d.model.iter().next().unwrap().handle;
    d.model.modify(h, |e| {
        if let EntityKind::Insert(i) = &mut e.kind {
            i.clip = None;
        }
    });
    for name in ["clip.dxf", "clip.dwg"] {
        let back = cadcraft_io::read(&cadcraft_io::write(&d, name).unwrap(), name).unwrap();
        assert_eq!(line_points(&back).len(), 2);
        assert!(!back.foreign.objects.iter().any(|o| o.kind == "SPATIAL_FILTER"));
    }
}

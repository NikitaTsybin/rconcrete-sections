use rconcrete_sections::{rolled::Representation, Shape, TEMPLATES};
use std::collections::BTreeMap;

#[test]
fn each_template_builds_with_required_dimensions() {
    let values = BTreeMap::from([("d", 50.), ("t", 4.), ("s", 5.), ("b", 60.), ("h", 90.)]);
    for t in TEMPLATES {
        let dims = BTreeMap::from_iter(t.required.iter().map(|&k| (k.to_owned(), values[k])));
        let shape = Shape::from_dimensions(t.key, dims.clone()).unwrap();
        let outline = shape
            .outline([2., 3.], 35., Representation::Original)
            .unwrap();
        assert!(outline.properties().unwrap().area > 0.);
        for ring in outline.rings(10.).unwrap() {
            assert_eq!(ring.first(), ring.last());
        }
        let mut missing = dims.clone();
        missing.remove(t.required[0]);
        assert!(Shape::from_dimensions(t.key, missing).is_err());
        let mut extra = dims;
        extra.insert("extra".into(), 2.);
        assert!(Shape::from_dimensions(t.key, extra).is_err());
    }
}

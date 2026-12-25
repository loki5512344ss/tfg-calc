use std::collections::HashSet;

use tfg_calc::catalog::{Catalog, forms, melted};

#[test]
fn melted_amounts_match_the_modpack_scripts() {
    // calcAmountOfMetalProcessed(base, purity) worked out by hand.
    assert_eq!(melted(36, 100), 36);
    assert_eq!(melted(24, 90), 21);
    assert_eq!(melted(36, 90), 31);
    assert_eq!(melted(48, 90), 42);
    assert_eq!(melted(36, 85), 30);
    assert_eq!(melted(80, 90), 72);
    assert_eq!(melted(100, 85), 84);
}

#[test]
fn catalog_is_consistent() {
    let catalog = Catalog::load().unwrap();
    assert_eq!(catalog.alloys.len(), 16);
    let ids: HashSet<_> = catalog.metals.iter().map(|metal| &metal.id).collect();
    assert_eq!(ids.len(), catalog.metals.len());
    let items: HashSet<_> = catalog.items.iter().map(|item| &item.name).collect();
    assert_eq!(items.len(), catalog.items.len());
    assert!(catalog.items.iter().all(|item| (1..=3).contains(&item.rules.len())));
    for alloy in &catalog.alloys {
        assert!(catalog.metal(&alloy.metal).is_some(), "{}", alloy.metal);
        for part in &alloy.parts {
            assert!(catalog.metal(&part.metal).is_some(), "{}", part.metal);
        }
        assert!(alloy.parts.iter().map(|part| part.min).sum::<u32>() <= 100);
        assert!(alloy.parts.iter().map(|part| part.max).sum::<u32>() >= 100);
    }
    for metal in &catalog.metals {
        assert!(forms(None).iter().chain(&forms(metal.ores.first())).all(|form| form.amount > 0));
    }
}

#[test]
fn search_ignores_case_yo_and_word_order() {
    let catalog = Catalog::load().unwrap();
    let names = |query: &str| -> Vec<&str> {
        catalog.find_items(query).into_iter().map(|i| catalog.items[i].name.as_str()).collect()
    };
    assert_eq!(names("ШАХТЕРСКИЙ"), ["Шахтёрский молот"]);
    assert_eq!(names(" молот шахт "), ["Шахтёрский молот"]);
    assert!(names("кирка").contains(&"Кирка геолога"));
    assert!(names("нет такого").is_empty());
    assert_eq!(names("").len(), catalog.items.len());
}

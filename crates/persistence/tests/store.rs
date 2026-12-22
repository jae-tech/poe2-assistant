use domain::*;
use market::{PriceKind, PriceObservation};
use persistence::Store;

fn named(name: &str) -> Profile {
    Profile {
        name: name.into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn data_survives_reopening_the_file() {
    let path = std::env::temp_dir().join(format!("poe2-store-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let store = Store::open(&path).await.unwrap();
        let p = store.save_profile(named("가")).await.unwrap();
        store
            .set_equipment(p.id, EquipSlot::Belt, Some("글"))
            .await
            .unwrap();
    }
    let store = Store::open(&path).await.unwrap();
    let p = store.active_profile().await.unwrap().unwrap();
    assert_eq!(p.name, "가");
    assert_eq!(
        store.equipment(p.id).await.unwrap(),
        [(EquipSlot::Belt, "글".to_owned())]
    );
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
async fn saving_a_profile_again_updates_it() {
    let store = Store::in_memory().await.unwrap();
    let mut p = store.save_profile(named("가")).await.unwrap();
    p.stats.level = Some(45);
    store.save_profile(p.clone()).await.unwrap();
    assert_eq!(store.profiles().await.unwrap(), [p]);
}

#[tokio::test]
async fn the_active_profile_falls_back_when_deleted() {
    let store = Store::in_memory().await.unwrap();
    assert_eq!(store.active_profile().await.unwrap(), None);
    let a = store.save_profile(named("가")).await.unwrap();
    let b = store.save_profile(named("나")).await.unwrap();
    store.set_active_profile(b.id).await.unwrap();
    assert_eq!(store.active_profile().await.unwrap().unwrap().id, b.id);
    store.delete_profile(b.id).await.unwrap();
    assert_eq!(store.active_profile().await.unwrap().unwrap().id, a.id);
}

#[tokio::test]
async fn deleting_a_profile_deletes_its_equipment() {
    let store = Store::in_memory().await.unwrap();
    let p = store.save_profile(named("가")).await.unwrap();
    store
        .set_equipment(p.id, EquipSlot::Belt, Some("글"))
        .await
        .unwrap();
    store.delete_profile(p.id).await.unwrap();
    assert!(store.equipment(p.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_same_item_is_saved_once() {
    let store = Store::in_memory().await.unwrap();
    store.save_item("k", "글").await.unwrap();
    store.save_item("k", "글").await.unwrap();
    assert_eq!(store.saved_items().await.unwrap().len(), 1);
}

#[tokio::test]
async fn prices_belong_to_one_item() {
    let store = Store::in_memory().await.unwrap();
    let price = PriceObservation {
        id: 0,
        item_key: "k".into(),
        kind: PriceKind::Sold,
        amount: 3.0,
        currency: "엑잘티드".into(),
        league: "리그".into(),
        observed_at: 0,
    };
    store.add_price(&price).await.unwrap();
    let found = store.prices("k").await.unwrap();
    assert_eq!((found[0].amount, found[0].kind), (3.0, PriceKind::Sold));
    assert!(store.prices("other").await.unwrap().is_empty());
}

#[tokio::test]
async fn deleting_records_keeps_the_settings() {
    let store = Store::in_memory().await.unwrap();
    store.save_profile(named("가")).await.unwrap();
    store.set_setting("overlay", &80).await.unwrap();
    store.delete_records().await.unwrap();
    assert!(store.profiles().await.unwrap().is_empty());
    assert_eq!(store.setting::<i32>("overlay").await.unwrap(), Some(80));
}

#[tokio::test]
async fn changing_a_slot_returns_what_was_there() {
    let path = std::env::temp_dir().join(format!("poe2-slots-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let store = Store::open(&path).await.unwrap();
    let p = store.save_profile(named("나")).await.unwrap();
    let put = |raw| store.set_equipment(p.id, EquipSlot::Belt, raw);
    assert_eq!(put(Some("첫째")).await.unwrap(), None);
    assert_eq!(put(Some("둘째")).await.unwrap().as_deref(), Some("첫째"));
    assert_eq!(put(None).await.unwrap().as_deref(), Some("둘째"));
    assert!(store.equipment(p.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_build_belongs_to_its_profile() {
    let store = Store::in_memory().await.unwrap();
    let p = store.save_profile(named("가")).await.unwrap();
    assert_eq!(store.build::<Vec<String>>(p.id).await.unwrap(), None);
    let guides = vec!["생명력".to_owned()];
    store.set_build(p.id, "{}", &guides).await.unwrap();
    store.set_build(p.id, "{1}", &guides).await.unwrap();
    assert_eq!(
        store.build(p.id).await.unwrap(),
        Some(("{1}".to_owned(), guides))
    );
    store.delete_profile(p.id).await.unwrap();
    assert_eq!(store.build::<Vec<String>>(p.id).await.unwrap(), None);
}

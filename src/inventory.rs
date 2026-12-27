//! Socle d'inventaire V2, indépendant de l'IHM et du réseau.
//!
//! Les définitions décrivent les types d'objets ; les instances décrivent ce
//! que le joueur possède. Les identifiants sont des identifiants domaine, pas
//! des noms de fichiers PNG ou des seuils. Les règles d'achat et de pouvoirs V3
//! ne sont volontairement pas implémentées ici.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemCategory {
    Badge,
    Object,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InventorySection {
    Badges,
    Objects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemOrigin {
    BadgeThreshold,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemState {
    Owned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ItemKind {
    Badge { rank: u8, threshold: u64 },
    Generic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDefinition {
    pub definition_id: String,
    pub category: ItemCategory,
    pub name: String,
    pub unique: bool,
    pub kind: ItemKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemInstance {
    pub instance_id: String,
    pub definition_id: String,
    pub category: ItemCategory,
    pub quantity: u32,
    pub acquired_sequence: u64,
    pub origin: ItemOrigin,
    pub state: ItemState,
    pub section: InventorySection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventorySnapshot {
    #[serde(default)]
    pub definitions: Vec<ItemDefinition>,
    pub items: Vec<ItemInstance>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acquisition {
    pub instance_id: String,
    pub definition_id: String,
    pub acquired_sequence: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum InventoryError {
    #[error("l'identifiant de définition est vide")]
    EmptyDefinitionId,
    #[error("l'identifiant d'instance est vide")]
    EmptyInstanceId,
    #[error("le nom de la définition est vide")]
    EmptyDefinitionName,
    #[error("la définition est incohérente avec sa catégorie")]
    InvalidDefinition,
    #[error("la quantité est invalide pour cette instance")]
    InvalidQuantity,
    #[error("la définition existe déjà")]
    DuplicateDefinition,
    #[error("l'instance ou l'objet unique existe déjà")]
    DuplicateInstance,
    #[error("la définition existante a des attributs différents")]
    DefinitionMismatch,
    #[error("la définition référencée est inconnue")]
    UnknownDefinition,
    #[error("l'instance est inconnue")]
    UnknownInstance,
    #[error("la catégorie ou la section de l'instance est incohérente")]
    CategoryMismatch,
    #[error("l'origine est incohérente avec la catégorie de l'objet")]
    OriginMismatch,
    #[error("la séquence d'acquisition a atteint sa limite")]
    AcquisitionSequenceOverflow,
    #[error("les séquences d'acquisition ne sont pas strictement ordonnées")]
    InvalidAcquisitionOrder,
    #[error("un badge ne peut pas être retiré hors Reset global")]
    BadgeRemovalForbidden,
    #[error("un badge ne peut pas être modifié hors Reset global")]
    BadgeModificationForbidden,
}

#[derive(Debug, Clone, Default)]
pub struct Inventory {
    definitions: Vec<ItemDefinition>,
    items: Vec<ItemInstance>,
    next_acquisition_sequence: u64,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute une instance après validation centralisée. Aucun champ n'est
    /// modifié si une validation ou la séquence échoue.
    pub fn acquire(
        &mut self,
        definition: ItemDefinition,
        instance_id: String,
        origin: ItemOrigin,
        section: InventorySection,
        quantity: u32,
    ) -> Result<Acquisition, InventoryError> {
        validate_definition(&definition)?;
        validate_origin(definition.category, origin)?;
        validate_section(definition.category, section)?;
        if instance_id.is_empty() {
            return Err(InventoryError::EmptyInstanceId);
        }
        if quantity == 0 || (definition.unique && quantity != 1) {
            return Err(InventoryError::InvalidQuantity);
        }
        if self
            .items
            .iter()
            .any(|item| item.instance_id == instance_id)
        {
            return Err(InventoryError::DuplicateInstance);
        }

        let definition_id = definition.definition_id.clone();
        let mut is_new_definition = true;
        for existing in &self.definitions {
            if existing.definition_id == definition_id {
                if existing != &definition {
                    return Err(InventoryError::DefinitionMismatch);
                }
                is_new_definition = false;
                break;
            }
        }
        if definition.unique
            && self
                .items
                .iter()
                .any(|item| item.definition_id == definition_id)
        {
            return Err(InventoryError::DuplicateInstance);
        }

        let acquired_sequence = self
            .next_acquisition_sequence
            .checked_add(1)
            .ok_or(InventoryError::AcquisitionSequenceOverflow)?;
        let instance = ItemInstance {
            instance_id: instance_id.clone(),
            definition_id: definition_id.clone(),
            category: definition.category,
            quantity,
            acquired_sequence,
            origin,
            state: ItemState::Owned,
            section,
        };

        if is_new_definition {
            self.definitions.push(definition);
        }
        self.items.push(instance);
        self.next_acquisition_sequence = acquired_sequence;
        Ok(Acquisition {
            instance_id,
            definition_id,
            acquired_sequence,
        })
    }

    pub fn register_definition(
        &mut self,
        definition: ItemDefinition,
    ) -> Result<(), InventoryError> {
        validate_definition(&definition)?;
        if self
            .definitions
            .iter()
            .any(|existing| existing.definition_id == definition.definition_id)
        {
            return Err(InventoryError::DuplicateDefinition);
        }
        self.definitions.push(definition);
        Ok(())
    }

    /// Retrait limité aux objets génériques. Les badges sont conservés jusqu'au
    /// Reset global, même après une diminution du compteur virtuel.
    pub fn remove_item(&mut self, instance_id: &str) -> Result<ItemInstance, InventoryError> {
        let index = self
            .items
            .iter()
            .position(|item| item.instance_id == instance_id)
            .ok_or(InventoryError::UnknownInstance)?;
        if self.items[index].category == ItemCategory::Badge {
            return Err(InventoryError::BadgeRemovalForbidden);
        }
        Ok(self.items.remove(index))
    }

    /// Modification de quantité limitée aux objets génériques non uniques.
    pub fn set_quantity(&mut self, instance_id: &str, quantity: u32) -> Result<(), InventoryError> {
        let index = self
            .items
            .iter()
            .position(|item| item.instance_id == instance_id)
            .ok_or(InventoryError::UnknownInstance)?;
        let item = &self.items[index];
        if item.category == ItemCategory::Badge {
            return Err(InventoryError::BadgeModificationForbidden);
        }
        let definition = self
            .definitions
            .iter()
            .find(|definition| definition.definition_id == item.definition_id)
            .ok_or(InventoryError::UnknownDefinition)?;
        if quantity == 0 || (definition.unique && quantity != 1) {
            return Err(InventoryError::InvalidQuantity);
        }
        self.items[index].quantity = quantity;
        Ok(())
    }

    #[cfg(test)]
    pub fn items(&self) -> &[ItemInstance] {
        &self.items
    }

    #[cfg(test)]
    pub fn definitions(&self) -> &[ItemDefinition] {
        &self.definitions
    }

    pub fn get(&self, instance_id: &str) -> Option<&ItemInstance> {
        self.items
            .iter()
            .find(|item| item.instance_id == instance_id)
    }

    pub fn contains_definition(&self, definition_id: &str) -> bool {
        self.items
            .iter()
            .any(|item| item.definition_id == definition_id)
    }

    pub fn contains_instance(&self, instance_id: &str) -> bool {
        self.get(instance_id).is_some()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[cfg(test)]
    pub fn next_acquisition_sequence(&self) -> u64 {
        self.next_acquisition_sequence
    }

    pub fn snapshot(&self) -> InventorySnapshot {
        InventorySnapshot {
            definitions: self.definitions.clone(),
            items: self.items.clone(),
        }
    }

    /// Restaure un snapshot en refusant les références inconnues, les doublons
    /// et les ordres d'acquisition ambigus. La validation cryptographique est
    /// effectuée par le repository avant cet appel.
    pub fn from_snapshot(snapshot: InventorySnapshot) -> Result<Self, InventoryError> {
        let InventorySnapshot { definitions, items } = snapshot;
        let mut inventory = Self::new();
        for definition in definitions {
            inventory.register_definition(definition)?;
        }

        let mut previous_sequence = 0_u64;
        for item in items {
            if item.instance_id.is_empty() {
                return Err(InventoryError::EmptyInstanceId);
            }
            if item.acquired_sequence == 0 || item.acquired_sequence <= previous_sequence {
                return Err(InventoryError::InvalidAcquisitionOrder);
            }
            if inventory.contains_instance(&item.instance_id) {
                return Err(InventoryError::DuplicateInstance);
            }
            let definition_id = item.definition_id.clone();
            let definition_unique = {
                let definition = inventory
                    .definitions
                    .iter()
                    .find(|definition| definition.definition_id == definition_id)
                    .ok_or(InventoryError::UnknownDefinition)?;
                validate_instance_for_definition(&item, definition)?;
                definition.unique
            };
            if definition_unique && inventory.contains_definition(&definition_id) {
                return Err(InventoryError::DuplicateInstance);
            }
            previous_sequence = item.acquired_sequence;
            inventory.items.push(item);
        }
        inventory.next_acquisition_sequence = previous_sequence;
        Ok(inventory)
    }

    /// Efface les instances et le registre de l'époque. Les définitions statiques
    /// pourront être réenregistrées lors de la prochaine acquisition.
    pub fn clear(&mut self) {
        self.definitions.clear();
        self.items.clear();
        self.next_acquisition_sequence = 0;
    }
}

fn validate_definition(definition: &ItemDefinition) -> Result<(), InventoryError> {
    if definition.definition_id.is_empty() {
        return Err(InventoryError::EmptyDefinitionId);
    }
    if definition.name.is_empty() {
        return Err(InventoryError::EmptyDefinitionName);
    }
    match (definition.category, &definition.kind) {
        (ItemCategory::Badge, ItemKind::Badge { rank, threshold })
            if *rank > 0 && *threshold > 0 && definition.unique =>
        {
            Ok(())
        }
        (ItemCategory::Object, ItemKind::Generic) => Ok(()),
        _ => Err(InventoryError::InvalidDefinition),
    }
}

fn validate_origin(category: ItemCategory, origin: ItemOrigin) -> Result<(), InventoryError> {
    match (category, origin) {
        (ItemCategory::Badge, ItemOrigin::BadgeThreshold)
        | (ItemCategory::Object, ItemOrigin::Generic) => Ok(()),
        _ => Err(InventoryError::OriginMismatch),
    }
}

fn validate_section(
    category: ItemCategory,
    section: InventorySection,
) -> Result<(), InventoryError> {
    match (category, section) {
        (ItemCategory::Badge, InventorySection::Badges)
        | (ItemCategory::Object, InventorySection::Objects) => Ok(()),
        _ => Err(InventoryError::CategoryMismatch),
    }
}

fn validate_instance_for_definition(
    item: &ItemInstance,
    definition: &ItemDefinition,
) -> Result<(), InventoryError> {
    if item.category != definition.category {
        return Err(InventoryError::CategoryMismatch);
    }
    validate_origin(item.category, item.origin)?;
    validate_section(item.category, item.section)?;
    if item.quantity == 0 || (definition.unique && item.quantity != 1) {
        return Err(InventoryError::InvalidQuantity);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object_definition(definition_id: &str, unique: bool) -> ItemDefinition {
        ItemDefinition {
            definition_id: definition_id.to_string(),
            category: ItemCategory::Object,
            name: "Objet de test".to_string(),
            unique,
            kind: ItemKind::Generic,
        }
    }

    fn badge_definition(rank: u8) -> ItemDefinition {
        ItemDefinition {
            definition_id: format!("badge:test:{rank}"),
            category: ItemCategory::Badge,
            name: "Badge de test".to_string(),
            unique: true,
            kind: ItemKind::Badge {
                rank,
                threshold: 500,
            },
        }
    }

    #[test]
    fn acquisitions_keep_their_order_and_round_trip() {
        let mut inventory = Inventory::new();
        let first = inventory
            .acquire(
                object_definition("object:first", false),
                "instance:first".to_string(),
                ItemOrigin::Generic,
                InventorySection::Objects,
                2,
            )
            .unwrap();
        let second = inventory
            .acquire(
                badge_definition(1),
                "instance:badge:1".to_string(),
                ItemOrigin::BadgeThreshold,
                InventorySection::Badges,
                1,
            )
            .unwrap();

        assert_eq!(first.acquired_sequence, 1);
        assert_eq!(second.acquired_sequence, 2);
        assert_eq!(inventory.items()[0].instance_id, "instance:first");
        assert_eq!(inventory.items()[1].instance_id, "instance:badge:1");

        let encoded = serde_json::to_string(&inventory.snapshot()).unwrap();
        let decoded: InventorySnapshot = serde_json::from_str(&encoded).unwrap();
        let restored = Inventory::from_snapshot(decoded).unwrap();
        assert_eq!(restored.snapshot(), inventory.snapshot());
        assert_eq!(restored.next_acquisition_sequence(), 2);
    }

    #[test]
    fn duplicate_or_mismatched_definitions_are_atomic_errors() {
        let mut inventory = Inventory::new();
        inventory
            .acquire(
                object_definition("object:unique", true),
                "instance:one".to_string(),
                ItemOrigin::Generic,
                InventorySection::Objects,
                1,
            )
            .unwrap();
        let before = inventory.snapshot();

        assert_eq!(
            inventory.acquire(
                object_definition("object:unique", true),
                "instance:two".to_string(),
                ItemOrigin::Generic,
                InventorySection::Objects,
                1,
            ),
            Err(InventoryError::DuplicateInstance)
        );
        assert_eq!(inventory.snapshot(), before);

        let mut changed = object_definition("object:unique", true);
        changed.name = "Nom différent".to_string();
        assert_eq!(
            inventory.acquire(
                changed,
                "instance:three".to_string(),
                ItemOrigin::Generic,
                InventorySection::Objects,
                1,
            ),
            Err(InventoryError::DefinitionMismatch)
        );
        assert_eq!(inventory.snapshot(), before);
    }

    #[test]
    fn acquisition_rejects_an_origin_that_does_not_match_the_category() {
        let mut inventory = Inventory::new();

        assert_eq!(
            inventory.acquire(
                badge_definition(1),
                "instance:badge".to_string(),
                ItemOrigin::Generic,
                InventorySection::Badges,
                1,
            ),
            Err(InventoryError::OriginMismatch)
        );
        assert_eq!(
            inventory.acquire(
                object_definition("object:wrong-origin", false),
                "instance:object".to_string(),
                ItemOrigin::BadgeThreshold,
                InventorySection::Objects,
                1,
            ),
            Err(InventoryError::OriginMismatch)
        );
        assert!(inventory.is_empty());
        assert!(inventory.definitions().is_empty());
        assert_eq!(inventory.next_acquisition_sequence(), 0);
    }

    #[test]
    fn snapshot_loading_rejects_an_origin_that_does_not_match_the_category() {
        let badge_snapshot = InventorySnapshot {
            definitions: vec![badge_definition(1)],
            items: vec![ItemInstance {
                instance_id: "instance:badge".to_string(),
                definition_id: "badge:test:1".to_string(),
                category: ItemCategory::Badge,
                quantity: 1,
                acquired_sequence: 1,
                origin: ItemOrigin::Generic,
                state: ItemState::Owned,
                section: InventorySection::Badges,
            }],
        };
        assert_eq!(
            Inventory::from_snapshot(badge_snapshot).err(),
            Some(InventoryError::OriginMismatch)
        );

        let object_snapshot = InventorySnapshot {
            definitions: vec![object_definition("object:wrong-origin", false)],
            items: vec![ItemInstance {
                instance_id: "instance:object".to_string(),
                definition_id: "object:wrong-origin".to_string(),
                category: ItemCategory::Object,
                quantity: 1,
                acquired_sequence: 1,
                origin: ItemOrigin::BadgeThreshold,
                state: ItemState::Owned,
                section: InventorySection::Objects,
            }],
        };
        assert_eq!(
            Inventory::from_snapshot(object_snapshot).err(),
            Some(InventoryError::OriginMismatch)
        );
    }

    #[test]
    fn generic_objects_can_be_modified_and_removed_but_badges_cannot() {
        let mut inventory = Inventory::new();
        inventory
            .acquire(
                object_definition("object:consumable", false),
                "instance:consumable".to_string(),
                ItemOrigin::Generic,
                InventorySection::Objects,
                1,
            )
            .unwrap();
        inventory
            .acquire(
                badge_definition(1),
                "instance:badge".to_string(),
                ItemOrigin::BadgeThreshold,
                InventorySection::Badges,
                1,
            )
            .unwrap();

        inventory.set_quantity("instance:consumable", 4).unwrap();
        assert_eq!(inventory.get("instance:consumable").unwrap().quantity, 4);
        assert_eq!(
            inventory.set_quantity("instance:badge", 2),
            Err(InventoryError::BadgeModificationForbidden)
        );
        assert_eq!(
            inventory.remove_item("instance:badge"),
            Err(InventoryError::BadgeRemovalForbidden)
        );
        assert_eq!(
            inventory
                .remove_item("instance:consumable")
                .unwrap()
                .instance_id,
            "instance:consumable"
        );
        assert!(inventory.contains_definition("badge:test:1"));
    }

    #[test]
    fn invalid_snapshot_references_and_order_are_rejected() {
        let unknown = InventorySnapshot {
            definitions: Vec::new(),
            items: vec![ItemInstance {
                instance_id: "instance:unknown".to_string(),
                definition_id: "missing".to_string(),
                category: ItemCategory::Object,
                quantity: 1,
                acquired_sequence: 1,
                origin: ItemOrigin::Generic,
                state: ItemState::Owned,
                section: InventorySection::Objects,
            }],
        };
        assert_eq!(
            Inventory::from_snapshot(unknown).err(),
            Some(InventoryError::UnknownDefinition)
        );

        let definition = object_definition("object:one", false);
        let item = ItemInstance {
            instance_id: "instance:one".to_string(),
            definition_id: "object:one".to_string(),
            category: ItemCategory::Object,
            quantity: 1,
            acquired_sequence: 2,
            origin: ItemOrigin::Generic,
            state: ItemState::Owned,
            section: InventorySection::Objects,
        };
        let bad_order = InventorySnapshot {
            definitions: vec![definition.clone()],
            items: vec![
                item.clone(),
                ItemInstance {
                    instance_id: "instance:two".to_string(),
                    acquired_sequence: 1,
                    ..item
                },
            ],
        };
        assert_eq!(
            Inventory::from_snapshot(bad_order).err(),
            Some(InventoryError::InvalidAcquisitionOrder)
        );
    }

    #[test]
    fn clear_removes_all_owned_items_and_acquisition_history() {
        let mut inventory = Inventory::new();
        inventory
            .acquire(
                badge_definition(1),
                "instance:badge".to_string(),
                ItemOrigin::BadgeThreshold,
                InventorySection::Badges,
                1,
            )
            .unwrap();
        inventory.clear();
        assert!(inventory.is_empty());
        assert!(inventory.definitions().is_empty());
        assert_eq!(inventory.next_acquisition_sequence(), 0);
    }
}

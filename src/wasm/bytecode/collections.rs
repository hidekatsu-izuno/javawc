//! Runtime implementations for standard collections and traversal.

mod bit_set;
mod deque;
pub(super) mod empty;
mod enum_map;
mod enum_set;
pub(super) use enum_set::from_ordinal_bits;
mod list;
pub(super) mod locale;
pub(super) use list::MOD_COUNT as LIST_MOD_COUNT;
pub(super) use list::vector;
pub(super) mod map;
mod queue;
pub(super) mod resource_bundle;
mod set;
mod singleton;
mod singleton_set;
mod spliterators;
mod unmodifiable;

pub(super) use set::from_array as set_from_array;

pub(super) use bit_set::Helper as BitSetHelper;
pub(super) use deque::Helper as DequeHelper;
pub(super) use list::Helper as ListHelper;
pub(super) use resource_bundle::BUNDLE_PARENT;
pub(super) use singleton::{array_list, singleton_list, snapshot_list};

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC};

use super::{
    Body,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

const HAS_NEXT: &str = "()Z";
const NEXT: &str = "()Ljava/lang/Object;";
pub(super) const ENUMERATION: &str = "()Ljava/util/Enumeration;";
const ITERATOR: &str = "()Ljava/util/Iterator;";
const CONSUMER: &str = "java/util/function/Consumer";

fn constructor<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    use anyhow::Context;
    let class = linker.builtin_instance(builtin);
    let target = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let initializer = linker
        .construct(caller, &target, class, class)?
        .context("expected a built-in constructor")?;
    Ok((class, initializer))
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Enumeration,
    ArrayEnumeration,
    CompoundEnumeration,
    ResourceIterator,
    Iterator,
    EnumerationIterator,
    Iterable,
    Collection,
    SequencedCollection,
    SequencedSet,
    List,
    Set,
    ArraySet,
    HashSet,
    LinkedHashSet,
    AbstractSet,
    BitSet,
    EnumSet,
    RegularEnumSet,
    JumboEnumSet,
    EnumSetIterator,
    UnmodifiableSet,
    UnmodifiableIterator,
    UnmodifiableCollection,
    UnmodifiableList,
    UnmodifiableRandomAccessList,
    UnmodifiableListIterator,
    SynchronizedCollection,
    SynchronizedSet,
    ImmutableSet,
    ListIterator,
    RandomAccess,
    AbstractCollection,
    AbstractList,
    AbstractSequentialList,
    AbstractListIterator,
    AbstractListListIterator,
    Queue,
    Deque,
    AbstractQueue,
    ArrayDeque,
    ArrayDequeIterator,
    ArrayDequeDescendingIterator,
    ArrayDequeAppendConsumer,
    ReversedDeque,
    Spliterator,
    Spliterators,
    IteratorSpliterator,
    ArraySpliterator,
    ArrayDequeSpliterator,
    ResourceBundle,
    ListResourceBundle,
    PropertyResourceBundle,
    Locale,
    ResourceBundleEnumeration,
    BundleCacheEntry,
    BundleSearchFailure,
    ArrayList,
    LinkedList,
    LinkedListNode,
    LinkedListIterator,
    LinkedListDescendingIterator,
    ArrayListIterator,
    ArrayListListIterator,
    Vector,
    Stack,
    VectorIterator,
    VectorListIterator,
    VectorEnumeration,
    Collections,
    SetFromMap,
    SequencedSetFromMap,
    EmptyList,
    EmptySet,
    EmptyMap,
    SingletonMap,
    ImmutableMap1,
    ImmutableMapN,
    ImmutableMapKeys,
    ImmutableMapValues,
    ImmutableMapEntries,
    ImmutableMapSingleEntry,
    ImmutableMapIterator,
    KeyValueHolder,
    EmptyIterator,
    EmptyListIterator,
    EmptyEnumeration,
    SingletonList,
    SingletonSet,
    SingletonSetIterator,
    SingletonSetSpliterator,
    ImmutableList,
    ArraysList,
    SingletonListIterator,
    Map,
    SequencedMap,
    MapEntry,
    UnmodifiableMap,
    UnmodifiableEntrySet,
    UnmodifiableEntryIterator,
    UnmodifiableEntry,
    AbstractMap,
    ConcurrentMap,
    ConcurrentHashMap,
    ConcurrentCollectionView,
    ConcurrentKeySet,
    ConcurrentValues,
    ConcurrentEntries,
    ConcurrentTraverser,
    ConcurrentIterator,
    ConcurrentKeyIterator,
    ConcurrentValueIterator,
    ConcurrentEntryIterator,
    ConcurrentEntry,
    EnumMap,
    EnumMapKeys,
    EnumMapValues,
    EnumMapEntries,
    EnumMapIterator,
    EnumMapKeyIterator,
    EnumMapValueIterator,
    EnumMapEntryIterator,
    EnumMapEntry,
    HashMap,
    HashNode,
    IdentityHashMap,
    IdentityKeys,
    IdentityValues,
    IdentityEntries,
    IdentityIterator,
    IdentityKeyIterator,
    IdentityValueIterator,
    IdentityEntryIterator,
    IdentityEntry,
    IdentitySpliterator,
    IdentityKeySpliterator,
    IdentityValueSpliterator,
    IdentityEntrySpliterator,
    Dictionary,
    Hashtable,
    HashtableKeys,
    HashtableValues,
    HashtableEntries,
    HashtableEntry,
    HashtableEnumerator,
    Properties,
    PropertiesEntries,
    WeakHashMap,
    WeakEntry,
    WeakKeys,
    WeakValues,
    WeakEntries,
    WeakIterator,
    LinkedHashMap,
    LinkedHashEntry,
    ReversedLinkedMap,
    LinkedKeys,
    LinkedValues,
    LinkedEntries,
    SequencedKeys,
    SequencedValues,
    SequencedEntries,
    EntrySnapshot,
    SimpleEntry,
    SimpleImmutableEntry,
    HashKeys,
    HashValues,
    HashEntries,
    HashIterator,
}

impl Class {
    pub const ALL: &'static [Self] = &[
        Self::Enumeration,
        Self::ArrayEnumeration,
        Self::CompoundEnumeration,
        Self::ResourceIterator,
        Self::Iterator,
        Self::EnumerationIterator,
        Self::Iterable,
        Self::Collection,
        Self::SequencedCollection,
        Self::SequencedSet,
        Self::List,
        Self::Set,
        Self::ArraySet,
        Self::HashSet,
        Self::LinkedHashSet,
        Self::AbstractSet,
        Self::BitSet,
        Self::EnumSet,
        Self::RegularEnumSet,
        Self::JumboEnumSet,
        Self::EnumSetIterator,
        Self::UnmodifiableSet,
        Self::UnmodifiableIterator,
        Self::UnmodifiableCollection,
        Self::UnmodifiableList,
        Self::UnmodifiableRandomAccessList,
        Self::UnmodifiableListIterator,
        Self::SynchronizedCollection,
        Self::SynchronizedSet,
        Self::ImmutableSet,
        Self::ListIterator,
        Self::RandomAccess,
        Self::AbstractCollection,
        Self::AbstractList,
        Self::AbstractSequentialList,
        Self::AbstractListIterator,
        Self::AbstractListListIterator,
        Self::Queue,
        Self::Deque,
        Self::AbstractQueue,
        Self::ArrayDeque,
        Self::ArrayDequeIterator,
        Self::ArrayDequeDescendingIterator,
        Self::ArrayDequeAppendConsumer,
        Self::ReversedDeque,
        Self::Spliterator,
        Self::Spliterators,
        Self::IteratorSpliterator,
        Self::ArraySpliterator,
        Self::ArrayDequeSpliterator,
        Self::ResourceBundle,
        Self::ListResourceBundle,
        Self::PropertyResourceBundle,
        Self::Locale,
        Self::ResourceBundleEnumeration,
        Self::BundleCacheEntry,
        Self::BundleSearchFailure,
        Self::ArrayList,
        Self::LinkedList,
        Self::LinkedListNode,
        Self::LinkedListIterator,
        Self::LinkedListDescendingIterator,
        Self::ArrayListIterator,
        Self::ArrayListListIterator,
        Self::Vector,
        Self::Stack,
        Self::VectorIterator,
        Self::VectorListIterator,
        Self::VectorEnumeration,
        Self::Collections,
        Self::SetFromMap,
        Self::SequencedSetFromMap,
        Self::EmptyList,
        Self::EmptySet,
        Self::EmptyMap,
        Self::SingletonMap,
        Self::ImmutableMap1,
        Self::ImmutableMapN,
        Self::ImmutableMapKeys,
        Self::ImmutableMapValues,
        Self::ImmutableMapEntries,
        Self::ImmutableMapSingleEntry,
        Self::ImmutableMapIterator,
        Self::KeyValueHolder,
        Self::EmptyIterator,
        Self::EmptyListIterator,
        Self::EmptyEnumeration,
        Self::SingletonList,
        Self::SingletonSet,
        Self::SingletonSetIterator,
        Self::SingletonSetSpliterator,
        Self::ImmutableList,
        Self::ArraysList,
        Self::SingletonListIterator,
        Self::Map,
        Self::SequencedMap,
        Self::MapEntry,
        Self::UnmodifiableMap,
        Self::UnmodifiableEntrySet,
        Self::UnmodifiableEntryIterator,
        Self::UnmodifiableEntry,
        Self::AbstractMap,
        Self::ConcurrentMap,
        Self::ConcurrentHashMap,
        Self::ConcurrentCollectionView,
        Self::ConcurrentKeySet,
        Self::ConcurrentValues,
        Self::ConcurrentEntries,
        Self::ConcurrentTraverser,
        Self::ConcurrentIterator,
        Self::ConcurrentKeyIterator,
        Self::ConcurrentValueIterator,
        Self::ConcurrentEntryIterator,
        Self::ConcurrentEntry,
        Self::EnumMap,
        Self::EnumMapKeys,
        Self::EnumMapValues,
        Self::EnumMapEntries,
        Self::EnumMapIterator,
        Self::EnumMapKeyIterator,
        Self::EnumMapValueIterator,
        Self::EnumMapEntryIterator,
        Self::EnumMapEntry,
        Self::HashMap,
        Self::HashNode,
        Self::IdentityHashMap,
        Self::IdentityKeys,
        Self::IdentityValues,
        Self::IdentityEntries,
        Self::IdentityIterator,
        Self::IdentityKeyIterator,
        Self::IdentityValueIterator,
        Self::IdentityEntryIterator,
        Self::IdentityEntry,
        Self::IdentitySpliterator,
        Self::IdentityKeySpliterator,
        Self::IdentityValueSpliterator,
        Self::IdentityEntrySpliterator,
        Self::Dictionary,
        Self::Hashtable,
        Self::HashtableKeys,
        Self::HashtableValues,
        Self::HashtableEntries,
        Self::HashtableEntry,
        Self::HashtableEnumerator,
        Self::Properties,
        Self::PropertiesEntries,
        Self::WeakHashMap,
        Self::WeakEntry,
        Self::WeakKeys,
        Self::WeakValues,
        Self::WeakEntries,
        Self::WeakIterator,
        Self::LinkedHashMap,
        Self::LinkedHashEntry,
        Self::ReversedLinkedMap,
        Self::LinkedKeys,
        Self::LinkedValues,
        Self::LinkedEntries,
        Self::SequencedKeys,
        Self::SequencedValues,
        Self::SequencedEntries,
        Self::EntrySnapshot,
        Self::SimpleEntry,
        Self::SimpleImmutableEntry,
        Self::HashKeys,
        Self::HashValues,
        Self::HashEntries,
        Self::HashIterator,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Enumeration => "java/util/Enumeration",
            Self::ArrayEnumeration => "javawc/internal/ArrayEnumeration",
            Self::CompoundEnumeration => "javawc/internal/CompoundEnumeration",
            Self::ResourceIterator => "javawc/internal/ResourceIterator",
            Self::Iterator => "java/util/Iterator",
            Self::EnumerationIterator => "javawc/internal/EnumerationIterator",
            Self::Iterable => "java/lang/Iterable",
            Self::Collection => "java/util/Collection",
            Self::SequencedCollection => "java/util/SequencedCollection",
            Self::SequencedSet => "java/util/SequencedSet",
            Self::List => "java/util/List",
            Self::Set => "java/util/Set",
            Self::ArraySet => "javawc/internal/ArraySet",
            Self::HashSet => "java/util/HashSet",
            Self::LinkedHashSet => "java/util/LinkedHashSet",
            Self::AbstractSet => "java/util/AbstractSet",
            Self::BitSet => "java/util/BitSet",
            Self::EnumSet => "java/util/EnumSet",
            Self::RegularEnumSet => "java/util/RegularEnumSet",
            Self::JumboEnumSet => "java/util/JumboEnumSet",
            Self::EnumSetIterator => "javawc/internal/EnumSetIterator",
            Self::UnmodifiableSet => "javawc/internal/UnmodifiableSet",
            Self::UnmodifiableIterator => "javawc/internal/UnmodifiableIterator",
            Self::UnmodifiableCollection => "java/util/Collections$UnmodifiableCollection",
            Self::UnmodifiableList => "java/util/Collections$UnmodifiableList",
            Self::UnmodifiableRandomAccessList => {
                "java/util/Collections$UnmodifiableRandomAccessList"
            }
            Self::UnmodifiableListIterator => "java/util/Collections$UnmodifiableList$1",
            Self::SynchronizedCollection => "java/util/Collections$SynchronizedCollection",
            Self::SynchronizedSet => "java/util/Collections$SynchronizedSet",
            Self::ImmutableSet => "javawc/internal/ImmutableSet",
            Self::ListIterator => "java/util/ListIterator",
            Self::RandomAccess => "java/util/RandomAccess",
            Self::AbstractCollection => "java/util/AbstractCollection",
            Self::AbstractList => "java/util/AbstractList",
            Self::AbstractSequentialList => "java/util/AbstractSequentialList",
            Self::AbstractListIterator => "java/util/AbstractList$Itr",
            Self::AbstractListListIterator => "java/util/AbstractList$ListItr",
            Self::Queue => "java/util/Queue",
            Self::Deque => "java/util/Deque",
            Self::AbstractQueue => "java/util/AbstractQueue",
            Self::ArrayDeque => "java/util/ArrayDeque",
            Self::ArrayDequeIterator => "java/util/ArrayDeque$DeqIterator",
            Self::ArrayDequeDescendingIterator => "java/util/ArrayDeque$DescendingIterator",
            Self::ArrayDequeAppendConsumer => "javawc/internal/ArrayDequeAppendConsumer",
            Self::ReversedDeque => "java/util/ReverseOrderDequeView",
            Self::Spliterator => "java/util/Spliterator",
            Self::Spliterators => "java/util/Spliterators",
            Self::IteratorSpliterator => "java/util/Spliterators$IteratorSpliterator",
            Self::ArraySpliterator => "java/util/Spliterators$ArraySpliterator",
            Self::ArrayDequeSpliterator => "java/util/ArrayDeque$DeqSpliterator",
            Self::ResourceBundle => "java/util/ResourceBundle",
            Self::ListResourceBundle => "java/util/ListResourceBundle",
            Self::PropertyResourceBundle => "java/util/PropertyResourceBundle",
            Self::Locale => "java/util/Locale",
            Self::ResourceBundleEnumeration => "sun/util/ResourceBundleEnumeration",
            Self::BundleCacheEntry => "javawc/internal/ResourceBundleCacheEntry",
            Self::BundleSearchFailure => "javawc/internal/ResourceBundleSearchFailure",
            Self::ArrayList => "java/util/ArrayList",
            Self::LinkedList => "java/util/LinkedList",
            Self::LinkedListNode => "java/util/LinkedList$Node",
            Self::LinkedListIterator => "java/util/LinkedList$ListItr",
            Self::LinkedListDescendingIterator => "java/util/LinkedList$DescendingIterator",
            Self::ArrayListIterator => "java/util/ArrayList$Itr",
            Self::ArrayListListIterator => "java/util/ArrayList$ListItr",
            Self::Vector => "java/util/Vector",
            Self::Stack => "java/util/Stack",
            Self::VectorIterator => "java/util/Vector$Itr",
            Self::VectorListIterator => "java/util/Vector$ListItr",
            Self::VectorEnumeration => "java/util/Vector$1",
            Self::Collections => "java/util/Collections",
            Self::SetFromMap => "java/util/Collections$SetFromMap",
            Self::SequencedSetFromMap => "java/util/Collections$SequencedSetFromMap",
            Self::EmptyList => "java/util/Collections$EmptyList",
            Self::EmptySet => "java/util/Collections$EmptySet",
            Self::EmptyMap => "java/util/Collections$EmptyMap",
            Self::SingletonMap => "java/util/Collections$SingletonMap",
            Self::ImmutableMap1 => "java/util/ImmutableCollections$Map1",
            Self::ImmutableMapN => "java/util/ImmutableCollections$MapN",
            Self::ImmutableMapKeys => "javawc/internal/ImmutableMapKeys",
            Self::ImmutableMapValues => "javawc/internal/ImmutableMapValues",
            Self::ImmutableMapEntries => "java/util/ImmutableCollections$MapN$1",
            Self::ImmutableMapSingleEntry => "javawc/internal/ImmutableMapSingleEntry",
            Self::ImmutableMapIterator => "java/util/ImmutableCollections$MapN$MapNIterator",
            Self::KeyValueHolder => "java/util/KeyValueHolder",
            Self::EmptyIterator => "java/util/Collections$EmptyIterator",
            Self::EmptyListIterator => "java/util/Collections$EmptyListIterator",
            Self::EmptyEnumeration => "java/util/Collections$EmptyEnumeration",
            Self::SingletonList => "java/util/Collections$SingletonList",
            Self::SingletonSet => "java/util/Collections$SingletonSet",
            Self::SingletonSetIterator => "java/util/Collections$1",
            Self::SingletonSetSpliterator => "java/util/Collections$2",
            Self::ImmutableList => "javawc/internal/ImmutableList",
            Self::ArraysList => "java/util/Arrays$ArrayList",
            Self::SingletonListIterator => "javawc/internal/SingletonListIterator",
            Self::Map => "java/util/Map",
            Self::SequencedMap => "java/util/SequencedMap",
            Self::MapEntry => "java/util/Map$Entry",
            Self::UnmodifiableMap => "java/util/Collections$UnmodifiableMap",
            Self::UnmodifiableEntrySet => {
                "java/util/Collections$UnmodifiableMap$UnmodifiableEntrySet"
            }
            Self::UnmodifiableEntryIterator => {
                "java/util/Collections$UnmodifiableMap$UnmodifiableEntrySet$1"
            }
            Self::UnmodifiableEntry => {
                "java/util/Collections$UnmodifiableMap$UnmodifiableEntrySet$UnmodifiableEntry"
            }
            Self::AbstractMap => "java/util/AbstractMap",
            Self::ConcurrentMap => "java/util/concurrent/ConcurrentMap",
            Self::ConcurrentHashMap => "java/util/concurrent/ConcurrentHashMap",
            Self::ConcurrentCollectionView => {
                "java/util/concurrent/ConcurrentHashMap$CollectionView"
            }
            Self::ConcurrentKeySet => "java/util/concurrent/ConcurrentHashMap$KeySetView",
            Self::ConcurrentValues => "java/util/concurrent/ConcurrentHashMap$ValuesView",
            Self::ConcurrentEntries => "java/util/concurrent/ConcurrentHashMap$EntrySetView",
            Self::ConcurrentTraverser => "java/util/concurrent/ConcurrentHashMap$Traverser",
            Self::ConcurrentIterator => "java/util/concurrent/ConcurrentHashMap$BaseIterator",
            Self::ConcurrentKeyIterator => "java/util/concurrent/ConcurrentHashMap$KeyIterator",
            Self::ConcurrentValueIterator => "java/util/concurrent/ConcurrentHashMap$ValueIterator",
            Self::ConcurrentEntryIterator => "java/util/concurrent/ConcurrentHashMap$EntryIterator",
            Self::ConcurrentEntry => "java/util/concurrent/ConcurrentHashMap$MapEntry",
            Self::EnumMap => "java/util/EnumMap",
            Self::EnumMapKeys => "java/util/EnumMap$KeySet",
            Self::EnumMapValues => "java/util/EnumMap$Values",
            Self::EnumMapEntries => "java/util/EnumMap$EntrySet",
            Self::EnumMapIterator => "java/util/EnumMap$EnumMapIterator",
            Self::EnumMapKeyIterator => "java/util/EnumMap$KeyIterator",
            Self::EnumMapValueIterator => "java/util/EnumMap$ValueIterator",
            Self::EnumMapEntryIterator => "java/util/EnumMap$EntryIterator",
            Self::EnumMapEntry => "java/util/EnumMap$EntryIterator$Entry",
            Self::HashMap => "java/util/HashMap",
            Self::HashNode => "java/util/HashMap$Node",
            Self::IdentityHashMap => "java/util/IdentityHashMap",
            Self::IdentityKeys => "java/util/IdentityHashMap$KeySet",
            Self::IdentityValues => "java/util/IdentityHashMap$Values",
            Self::IdentityEntries => "java/util/IdentityHashMap$EntrySet",
            Self::IdentityIterator => "java/util/IdentityHashMap$IdentityHashMapIterator",
            Self::IdentityKeyIterator => "java/util/IdentityHashMap$KeyIterator",
            Self::IdentityValueIterator => "java/util/IdentityHashMap$ValueIterator",
            Self::IdentityEntryIterator => "java/util/IdentityHashMap$EntryIterator",
            Self::IdentityEntry => "java/util/IdentityHashMap$EntryIterator$Entry",
            Self::IdentitySpliterator => "java/util/IdentityHashMap$IdentityHashMapSpliterator",
            Self::IdentityKeySpliterator => "java/util/IdentityHashMap$KeySpliterator",
            Self::IdentityValueSpliterator => "java/util/IdentityHashMap$ValueSpliterator",
            Self::IdentityEntrySpliterator => "java/util/IdentityHashMap$EntrySpliterator",
            Self::Dictionary => "java/util/Dictionary",
            Self::Hashtable => "java/util/Hashtable",
            Self::HashtableKeys => "java/util/Hashtable$KeySet",
            Self::HashtableValues => "java/util/Hashtable$ValueCollection",
            Self::HashtableEntries => "java/util/Hashtable$EntrySet",
            Self::HashtableEntry => "java/util/Hashtable$Entry",
            Self::HashtableEnumerator => "java/util/Hashtable$Enumerator",
            Self::Properties => "java/util/Properties",
            Self::PropertiesEntries => "java/util/Properties$EntrySet",
            Self::WeakHashMap => "java/util/WeakHashMap",
            Self::WeakEntry => "java/util/WeakHashMap$Entry",
            Self::WeakKeys => "java/util/WeakHashMap$KeySet",
            Self::WeakValues => "java/util/WeakHashMap$Values",
            Self::WeakEntries => "java/util/WeakHashMap$EntrySet",
            Self::WeakIterator => "javawc/internal/WeakHashMapIterator",
            Self::LinkedHashMap => "java/util/LinkedHashMap",
            Self::LinkedHashEntry => "java/util/LinkedHashMap$Entry",
            Self::ReversedLinkedMap => "java/util/LinkedHashMap$ReversedLinkedHashMapView",
            Self::LinkedKeys => "java/util/LinkedHashMap$LinkedKeySet",
            Self::LinkedValues => "java/util/LinkedHashMap$LinkedValues",
            Self::LinkedEntries => "java/util/LinkedHashMap$LinkedEntrySet",
            Self::SequencedKeys => "java/util/SequencedMap$1SeqKeySet",
            Self::SequencedValues => "java/util/SequencedMap$1SeqValues",
            Self::SequencedEntries => "java/util/SequencedMap$1SeqEntrySet",
            Self::EntrySnapshot => "jdk/internal/util/NullableKeyValueHolder",
            Self::SimpleEntry => "java/util/AbstractMap$SimpleEntry",
            Self::SimpleImmutableEntry => "java/util/AbstractMap$SimpleImmutableEntry",
            Self::HashKeys => "java/util/HashMap$KeySet",
            Self::HashValues => "java/util/HashMap$Values",
            Self::HashEntries => "java/util/HashMap$EntrySet",
            Self::HashIterator => "javawc/internal/HashMapIterator",
        }
    }

    pub fn since(self) -> u16 {
        if matches!(
            self,
            Self::SequencedCollection
                | Self::SequencedSet
                | Self::SequencedMap
                | Self::SequencedSetFromMap
                | Self::ReversedLinkedMap
                | Self::EntrySnapshot
                | Self::SequencedKeys
                | Self::SequencedValues
                | Self::SequencedEntries
                | Self::ReversedDeque
        ) {
            21
        } else if matches!(
            self,
            Self::ArrayDequeAppendConsumer | Self::PropertiesEntries
        ) {
            11
        } else if matches!(
            self,
            Self::ResourceIterator
                | Self::ImmutableMap1
                | Self::ImmutableMapN
                | Self::ImmutableMapKeys
                | Self::ImmutableMapValues
                | Self::ImmutableMapEntries
                | Self::ImmutableMapSingleEntry
                | Self::ImmutableMapIterator
                | Self::KeyValueHolder
        ) {
            9
        } else {
            8
        }
    }

    pub fn is_interface(self) -> bool {
        matches!(
            self,
            Self::Enumeration
                | Self::Iterator
                | Self::Iterable
                | Self::Collection
                | Self::SequencedCollection
                | Self::SequencedSet
                | Self::List
                | Self::Set
                | Self::Queue
                | Self::Deque
                | Self::Spliterator
                | Self::ListIterator
                | Self::RandomAccess
                | Self::Map
                | Self::ConcurrentMap
                | Self::SequencedMap
                | Self::MapEntry
        )
    }

    pub fn access(self) -> u16 {
        match self {
            class if class.is_interface() => PUBLIC | ABSTRACT | INTERFACE,
            Self::AbstractCollection
            | Self::AbstractList
            | Self::AbstractSequentialList
            | Self::AbstractQueue
            | Self::ResourceBundle
            | Self::ListResourceBundle
            | Self::AbstractSet
            | Self::Dictionary
            | Self::EnumSet
            | Self::AbstractMap => PUBLIC | ABSTRACT,
            Self::ArrayList
            | Self::LinkedList
            | Self::ArrayDeque
            | Self::Vector
            | Self::Stack
            | Self::HashSet
            | Self::BitSet
            | Self::LinkedHashSet
            | Self::HashMap
            | Self::Hashtable
            | Self::Properties
            | Self::IdentityHashMap
            | Self::WeakHashMap
            | Self::ConcurrentHashMap
            | Self::EnumMap
            | Self::PropertyResourceBundle
            | Self::ResourceBundleEnumeration
            | Self::LinkedHashMap => PUBLIC,
            Self::ArraysList => FINAL,
            Self::Spliterators => PUBLIC | FINAL,
            Self::EmptyList
            | Self::EmptySet
            | Self::SingletonSet
            | Self::EmptyMap
            | Self::SingletonMap
            | Self::EmptyIterator
            | Self::EmptyListIterator
            | Self::EmptyEnumeration => 0,
            Self::AbstractListIterator
            | Self::AbstractListListIterator
            | Self::ArrayListIterator
            | Self::ArrayListListIterator
            | Self::LinkedListIterator
            | Self::LinkedListDescendingIterator
            | Self::VectorIterator
            | Self::VectorListIterator
            | Self::VectorEnumeration
            | Self::EnumMapKeys
            | Self::EnumMapValues
            | Self::EnumMapEntries
            | Self::EnumMapKeyIterator
            | Self::EnumMapValueIterator
            | Self::EnumMapEntryIterator
            | Self::EnumMapEntry => 0,
            Self::EnumMapIterator => ABSTRACT,
            Self::IdentityIterator => ABSTRACT,
            Self::IdentityKeys
            | Self::IdentityValues
            | Self::IdentityEntries
            | Self::IdentityKeyIterator
            | Self::IdentityValueIterator
            | Self::IdentityEntryIterator
            | Self::IdentityEntry
            | Self::IdentitySpliterator => 0,
            Self::IdentityKeySpliterator
            | Self::IdentityValueSpliterator
            | Self::IdentityEntrySpliterator => FINAL,
            Self::SetFromMap | Self::SequencedSetFromMap => 0,
            Self::HashtableKeys
            | Self::HashtableValues
            | Self::HashtableEntries
            | Self::HashtableEnumerator
            | Self::HashtableEntry
            | Self::PropertiesEntries
            | Self::SynchronizedCollection
            | Self::SynchronizedSet => 0,
            Self::ConcurrentCollectionView => ABSTRACT,
            Self::ConcurrentTraverser | Self::ConcurrentIterator => 0,
            Self::ConcurrentValues
            | Self::ConcurrentEntries
            | Self::ConcurrentEntry
            | Self::ConcurrentKeyIterator
            | Self::ConcurrentValueIterator
            | Self::ConcurrentEntryIterator => FINAL,
            Self::UnmodifiableCollection
            | Self::UnmodifiableList
            | Self::UnmodifiableRandomAccessList => 0,
            Self::UnmodifiableListIterator => FINAL,
            Self::HashKeys | Self::HashValues | Self::HashEntries | Self::HashIterator => FINAL,
            Self::WeakEntry
            | Self::WeakKeys
            | Self::WeakValues
            | Self::WeakEntries
            | Self::WeakIterator => 0,
            Self::EntrySnapshot => PUBLIC | FINAL,
            Self::SimpleEntry | Self::SimpleImmutableEntry => PUBLIC,
            Self::ImmutableMap1 | Self::ImmutableMapN | Self::KeyValueHolder => FINAL,
            Self::ImmutableMapKeys
            | Self::ImmutableMapValues
            | Self::ImmutableMapEntries
            | Self::ImmutableMapSingleEntry
            | Self::ImmutableMapIterator => 0,
            Self::LinkedKeys
            | Self::LinkedValues
            | Self::LinkedEntries
            | Self::SequencedKeys
            | Self::SequencedValues
            | Self::SequencedEntries => FINAL,
            Self::RegularEnumSet | Self::JumboEnumSet | Self::EnumSetIterator => FINAL,
            Self::HashNode | Self::LinkedHashEntry | Self::ReversedLinkedMap => 0,
            Self::LinkedListNode => 0,
            Self::ArrayDequeIterator | Self::ArrayDequeDescendingIterator | Self::ReversedDeque => {
                0
            }
            Self::ArrayDequeSpliterator => FINAL,
            Self::ArrayDequeAppendConsumer => FINAL | crate::java::classfile::SYNTHETIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub fn parent(self) -> Builtin {
        Builtin::Collections(match self {
            Self::ArrayList
            | Self::Vector
            | Self::SingletonList
            | Self::ImmutableList
            | Self::ArraysList
            | Self::EmptyList => Self::AbstractList,
            Self::Stack => Self::Vector,
            Self::AbstractSequentialList => Self::AbstractList,
            Self::LinkedList => Self::AbstractSequentialList,
            Self::AbstractList | Self::AbstractQueue | Self::AbstractSet | Self::ArrayDeque => {
                Self::AbstractCollection
            }
            Self::AbstractListListIterator => Self::AbstractListIterator,
            Self::ListResourceBundle | Self::PropertyResourceBundle => Self::ResourceBundle,
            Self::HashSet | Self::EnumSet => Self::AbstractSet,
            Self::UnmodifiableEntrySet => Self::AbstractSet,
            Self::LinkedHashSet => Self::HashSet,
            Self::UnmodifiableList => Self::UnmodifiableCollection,
            Self::UnmodifiableRandomAccessList => Self::UnmodifiableList,
            Self::SynchronizedSet => Self::SynchronizedCollection,
            Self::Hashtable => Self::Dictionary,
            Self::Properties => Self::Hashtable,
            Self::SetFromMap => Self::AbstractSet,
            Self::SequencedSetFromMap => Self::SetFromMap,
            Self::RegularEnumSet | Self::JumboEnumSet => Self::EnumSet,
            Self::ImmutableSet | Self::EmptySet | Self::SingletonSet => Self::AbstractSet,
            Self::HashMap
            | Self::IdentityHashMap
            | Self::WeakHashMap
            | Self::ConcurrentHashMap
            | Self::EnumMap
            | Self::ReversedLinkedMap
            | Self::EmptyMap
            | Self::SingletonMap
            | Self::ImmutableMap1
            | Self::ImmutableMapN => Self::AbstractMap,
            Self::ImmutableMapKeys | Self::ImmutableMapEntries | Self::ImmutableMapSingleEntry => {
                Self::AbstractSet
            }
            Self::ImmutableMapValues => Self::AbstractCollection,
            Self::EmptyListIterator => Self::EmptyIterator,
            Self::LinkedHashMap => Self::HashMap,
            Self::LinkedHashEntry => Self::HashNode,
            Self::WeakEntry => return Builtin::Reference(super::references::Class::Weak),
            Self::HashKeys
            | Self::HashtableKeys
            | Self::HashtableEntries
            | Self::IdentityKeys
            | Self::IdentityEntries
            | Self::WeakKeys
            | Self::WeakEntries
            | Self::EnumMapKeys
            | Self::EnumMapEntries
            | Self::HashEntries
            | Self::LinkedKeys
            | Self::LinkedEntries
            | Self::SequencedKeys
            | Self::SequencedEntries => Self::AbstractSet,
            Self::HashValues
            | Self::HashtableValues
            | Self::IdentityValues
            | Self::WeakValues
            | Self::EnumMapValues
            | Self::LinkedValues
            | Self::SequencedValues => Self::AbstractCollection,
            Self::ArrayListListIterator => Self::ArrayListIterator,
            Self::VectorListIterator => Self::VectorIterator,
            Self::EnumMapKeyIterator | Self::EnumMapValueIterator | Self::EnumMapEntryIterator => {
                Self::EnumMapIterator
            }
            Self::ConcurrentKeySet | Self::ConcurrentValues | Self::ConcurrentEntries => {
                Self::ConcurrentCollectionView
            }
            Self::ConcurrentKeyIterator
            | Self::ConcurrentValueIterator
            | Self::ConcurrentEntryIterator => Self::ConcurrentIterator,
            Self::ConcurrentIterator => Self::ConcurrentTraverser,
            Self::IdentityKeyIterator
            | Self::IdentityValueIterator
            | Self::IdentityEntryIterator => Self::IdentityIterator,
            Self::IdentityKeySpliterator
            | Self::IdentityValueSpliterator
            | Self::IdentityEntrySpliterator => Self::IdentitySpliterator,
            _ => return Builtin::Object,
        })
    }

    pub fn interfaces(self, release: u16) -> &'static [Builtin] {
        use Builtin::Collections;
        match self {
            Self::ArrayEnumeration
            | Self::CompoundEnumeration
            | Self::EmptyEnumeration
            | Self::ResourceBundleEnumeration
            | Self::VectorEnumeration => &[Collections(Self::Enumeration)],
            Self::EnumerationIterator
            | Self::ResourceIterator
            | Self::AbstractListIterator
            | Self::ArrayListIterator
            | Self::LinkedListDescendingIterator
            | Self::ArrayDequeIterator
            | Self::ArrayDequeDescendingIterator
            | Self::VectorIterator
            | Self::EnumSetIterator
            | Self::EnumMapIterator
            | Self::EmptyIterator
            | Self::SingletonSetIterator
            | Self::ListIterator
            | Self::UnmodifiableEntryIterator
            | Self::UnmodifiableIterator => &[Collections(Self::Iterator)],
            Self::AbstractListListIterator
            | Self::ArrayListListIterator
            | Self::LinkedListIterator
            | Self::VectorListIterator => &[Collections(Self::ListIterator)],
            Self::SingletonListIterator
            | Self::UnmodifiableListIterator
            | Self::EmptyListIterator => &[Collections(Self::ListIterator)],
            Self::Collection => &[Collections(Self::Iterable)],
            Self::AbstractCollection | Self::SequencedCollection => {
                &[Collections(Self::Collection)]
            }
            Self::List if release >= 21 => &[Collections(Self::SequencedCollection)],
            Self::SequencedSet => &[
                Collections(Self::SequencedCollection),
                Collections(Self::Set),
            ],
            Self::List | Self::Queue | Self::Set => &[Collections(Self::Collection)],
            Self::Deque if release >= 21 => &[
                Collections(Self::Queue),
                Collections(Self::SequencedCollection),
            ],
            Self::Deque => &[Collections(Self::Queue)],
            Self::ArrayDeque => &[
                Collections(Self::Deque),
                Builtin::Cloneable,
                Builtin::Serializable,
            ],
            Self::ReversedDeque => &[Collections(Self::Deque)],
            Self::ArrayDequeSpliterator
            | Self::SingletonSetSpliterator
            | Self::IdentityKeySpliterator
            | Self::IdentityValueSpliterator
            | Self::IdentityEntrySpliterator
            | Self::IteratorSpliterator
            | Self::ArraySpliterator => &[Collections(Self::Spliterator)],
            Self::ArrayDequeAppendConsumer => &[Builtin::Sam(super::sam::CONSUMER)],
            Self::AbstractQueue => &[Collections(Self::Queue)],
            Self::ArraySet | Self::AbstractSet => &[Collections(Self::Set)],
            Self::SetFromMap => &[Collections(Self::Set), Builtin::Serializable],
            Self::SequencedSetFromMap => &[Collections(Self::SequencedSet)],
            Self::UnmodifiableSet => &[Collections(Self::Set), Builtin::Serializable],
            Self::UnmodifiableCollection => &[Collections(Self::Collection), Builtin::Serializable],
            Self::SynchronizedCollection => &[Collections(Self::Collection), Builtin::Serializable],
            Self::SynchronizedSet | Self::PropertiesEntries => &[Collections(Self::Set)],
            Self::UnmodifiableList => &[Collections(Self::List)],
            Self::UnmodifiableRandomAccessList => &[Collections(Self::RandomAccess)],
            Self::ImmutableSet
            | Self::EmptySet
            | Self::EmptyMap
            | Self::SingletonSet
            | Self::SingletonMap
            | Self::ImmutableMap1
            | Self::ImmutableMapN => &[Builtin::Serializable],
            Self::BitSet | Self::EnumSet | Self::EnumMap => {
                &[Builtin::Cloneable, Builtin::Serializable]
            }
            Self::Locale => &[Builtin::Cloneable, Builtin::Serializable],
            Self::HashSet => &[
                Collections(Self::Set),
                Builtin::Cloneable,
                Builtin::Serializable,
            ],
            Self::SingletonList | Self::ImmutableList | Self::ArraysList | Self::EmptyList => {
                &[Collections(Self::RandomAccess), Builtin::Serializable]
            }
            Self::AbstractList => &[Collections(Self::List)],
            Self::AbstractMap | Self::SequencedMap => &[Collections(Self::Map)],
            Self::UnmodifiableMap => &[Collections(Self::Map), Builtin::Serializable],
            Self::UnmodifiableEntrySet => &[Builtin::Serializable],
            Self::UnmodifiableEntry => &[Collections(Self::MapEntry)],
            Self::ConcurrentMap => &[Collections(Self::Map)],
            Self::ConcurrentHashMap => &[Collections(Self::ConcurrentMap), Builtin::Serializable],
            Self::ConcurrentCollectionView => {
                &[Collections(Self::Collection), Builtin::Serializable]
            }
            Self::ConcurrentKeySet | Self::ConcurrentEntries => &[Collections(Self::Set)],
            Self::ConcurrentKeyIterator | Self::ConcurrentValueIterator => {
                &[Collections(Self::Iterator), Collections(Self::Enumeration)]
            }
            Self::ConcurrentEntryIterator => &[Collections(Self::Iterator)],
            Self::ConcurrentEntry => &[Collections(Self::MapEntry)],
            Self::LinkedHashMap if release >= 21 => &[Collections(Self::SequencedMap)],
            Self::ReversedLinkedMap => &[Collections(Self::SequencedMap)],
            Self::LinkedKeys | Self::LinkedEntries if release >= 21 => {
                &[Collections(Self::SequencedSet)]
            }
            Self::LinkedValues if release >= 21 => &[Collections(Self::SequencedCollection)],
            Self::SequencedKeys | Self::SequencedEntries => &[Collections(Self::SequencedSet)],
            Self::SequencedValues => &[Collections(Self::SequencedCollection)],
            Self::HashMap | Self::IdentityHashMap | Self::Hashtable => &[
                Collections(Self::Map),
                Builtin::Cloneable,
                Builtin::Serializable,
            ],
            Self::WeakHashMap => &[Collections(Self::Map)],
            Self::HashNode
            | Self::HashtableEntry
            | Self::IdentityEntry
            | Self::WeakEntry
            | Self::EntrySnapshot
            | Self::KeyValueHolder
            | Self::EnumMapEntry => &[Collections(Self::MapEntry)],
            Self::SimpleEntry | Self::SimpleImmutableEntry => {
                &[Collections(Self::MapEntry), Builtin::Serializable]
            }
            Self::HashIterator | Self::IdentityIterator | Self::WeakIterator => {
                &[Collections(Self::Iterator)]
            }
            Self::ImmutableMapIterator => &[Collections(Self::Iterator)],
            Self::HashtableEnumerator => {
                &[Collections(Self::Iterator), Collections(Self::Enumeration)]
            }
            Self::ArrayList | Self::Vector => &[
                Collections(Self::List),
                Collections(Self::RandomAccess),
                Builtin::Cloneable,
                Builtin::Serializable,
            ],
            Self::LinkedList => &[
                Collections(Self::List),
                Collections(Self::Deque),
                Builtin::Cloneable,
                Builtin::Serializable,
            ],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::ArrayEnumeration => &[PAYLOAD, ValType::I32, ValType::I32],
            Self::CompoundEnumeration => &[PAYLOAD; 2],
            Self::ResourceIterator => &[PAYLOAD; 3],
            Self::EnumerationIterator
            | Self::ArraySet
            | Self::HashSet
            | Self::ImmutableSet
            | Self::UnmodifiableSet
            | Self::UnmodifiableCollection
            | Self::UnmodifiableListIterator
            | Self::UnmodifiableEntrySet
            | Self::UnmodifiableEntryIterator
            | Self::UnmodifiableEntry
            | Self::UnmodifiableIterator => &[PAYLOAD],
            Self::UnmodifiableMap => &[PAYLOAD; 4],
            Self::SingletonMap => &[PAYLOAD; 5],
            Self::ImmutableMap1 => &[PAYLOAD; 4],
            Self::ImmutableMapN => &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD],
            Self::ImmutableMapKeys
            | Self::ImmutableMapValues
            | Self::ImmutableMapEntries
            | Self::ImmutableMapSingleEntry => &[PAYLOAD],
            Self::ImmutableMapIterator => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32],
            Self::KeyValueHolder => &[PAYLOAD; 2],
            Self::SynchronizedCollection | Self::Properties => &[PAYLOAD; 2],
            Self::SetFromMap => &[PAYLOAD; 2],
            Self::AbstractList => &[ValType::I32],
            Self::ResourceBundle => &[PAYLOAD; 4],
            Self::ListResourceBundle | Self::PropertyResourceBundle => &[PAYLOAD],
            Self::Locale => &[PAYLOAD; 4],
            Self::ResourceBundleEnumeration => &[PAYLOAD; 4],
            Self::BundleCacheEntry => &[PAYLOAD; 4],
            Self::BundleSearchFailure => &[PAYLOAD],
            Self::BitSet => bit_set::FIELDS,
            Self::EnumSet => enum_set::FIELDS,
            Self::EnumSetIterator => enum_set::ITERATOR_FIELDS,
            Self::EnumMap => enum_map::FIELDS,
            Self::EnumMapKeys | Self::EnumMapValues | Self::EnumMapEntries => &[PAYLOAD],
            Self::EnumMapIterator => enum_map::ITERATOR_FIELDS,
            Self::EnumMapEntryIterator => &[PAYLOAD],
            Self::EnumMapEntry => &[PAYLOAD, ValType::I32],
            Self::ArrayList => &[PAYLOAD, ValType::I32],
            Self::LinkedList => &[ValType::I32, PAYLOAD, PAYLOAD],
            Self::ArrayDeque => deque::FIELDS,
            Self::ArrayDequeIterator | Self::ArrayDequeDescendingIterator => deque::ITERATOR_FIELDS,
            Self::ArrayDequeSpliterator => deque::SPLITERATOR_FIELDS,
            Self::IteratorSpliterator => spliterators::ITERATOR_FIELDS,
            Self::ArraySpliterator => spliterators::ARRAY_FIELDS,
            Self::ReversedDeque | Self::ArrayDequeAppendConsumer => &[PAYLOAD],
            Self::LinkedListNode => &[PAYLOAD; 3],
            Self::LinkedListIterator => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32],
            Self::LinkedListDescendingIterator => &[PAYLOAD],
            Self::Vector => &[PAYLOAD, ValType::I32, ValType::I32],
            Self::VectorEnumeration => &[PAYLOAD, ValType::I32],
            Self::SingletonList | Self::ImmutableList | Self::ArraysList => &[PAYLOAD],
            Self::SingletonSet => &[PAYLOAD],
            Self::SingletonSetIterator | Self::SingletonSetSpliterator => &[PAYLOAD, ValType::I32],
            Self::SingletonListIterator => &[PAYLOAD, ValType::I32, ValType::I32],
            Self::AbstractListIterator | Self::ArrayListIterator | Self::VectorIterator => {
                &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32]
            }
            Self::HashMap | Self::IdentityHashMap | Self::Hashtable => map::FIELDS,
            Self::WeakHashMap => map::WEAK_FIELDS,
            Self::ConcurrentHashMap => map::CONCURRENT_FIELDS,
            Self::ConcurrentCollectionView | Self::ConcurrentKeySet => &[PAYLOAD],
            Self::ConcurrentTraverser => map::CONCURRENT_TRAVERSER_FIELDS,
            Self::ConcurrentIterator => &[PAYLOAD; 2],
            Self::ConcurrentEntry => &[PAYLOAD; 3],
            Self::HashNode | Self::HashtableEntry => map::NODE_FIELDS,
            Self::WeakEntry => map::WEAK_ENTRY_FIELDS,
            Self::LinkedHashMap => map::LINKED_FIELDS,
            Self::LinkedHashEntry => &[PAYLOAD, PAYLOAD],
            Self::ReversedLinkedMap => &[PAYLOAD],
            Self::LinkedKeys | Self::LinkedValues | Self::LinkedEntries => &[PAYLOAD, ValType::I32],
            Self::EntrySnapshot | Self::SimpleEntry | Self::SimpleImmutableEntry => {
                &[PAYLOAD, PAYLOAD]
            }
            Self::SequencedKeys | Self::SequencedValues | Self::SequencedEntries => &[PAYLOAD],
            Self::HashKeys
            | Self::HashValues
            | Self::HashEntries
            | Self::IdentityKeys
            | Self::IdentityValues
            | Self::IdentityEntries
            | Self::HashtableKeys
            | Self::HashtableValues
            | Self::HashtableEntries
            | Self::PropertiesEntries
            | Self::IdentityEntryIterator
            | Self::IdentityEntry
            | Self::WeakKeys
            | Self::WeakValues
            | Self::WeakEntries => &[PAYLOAD],
            Self::HashIterator | Self::IdentityIterator | Self::HashtableEnumerator => {
                map::ITERATOR_FIELDS
            }
            Self::IdentitySpliterator => map::IDENTITY_SPLITERATOR_FIELDS,
            Self::WeakIterator => map::WEAK_ITERATOR_FIELDS,
            _ => &[],
        }
    }
}

use Class::*;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    HasMore,
    NextElement,
    AsIterator,
    DelegateHasMore,
    DelegateNext,
    CompoundEnumeration(bool),
    ResourceIterator(bool),
    Remove,
    ForEachRemaining,
    AddAll,
    Stream(bool),
    List(list::Method),
    Queue(queue::Method),
    Deque(deque::Method),
    Locale(locale::Method),
    ResourceBundle(resource_bundle::Method),
    Set(set::Method),
    BitSet(bit_set::Method),
    EnumSet(enum_set::Method),
    EnumMap(enum_map::Method),
    Empty(empty::Method),
    Map(map::Method),
    Singleton(singleton::Method),
    SingletonSet(singleton_set::Method),
    Spliterators(spliterators::Method),
    Unmodifiable(unmodifiable::Method),
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Enumeration, "hasMoreElements", HAS_NEXT) => Self::Abstract,
        (Enumeration, "nextElement", NEXT) => Self::Abstract,
        (Enumeration, "asIterator", ITERATOR) => Self::AsIterator,
        (ArrayEnumeration, "hasMoreElements", HAS_NEXT) => Self::HasMore,
        (ArrayEnumeration, "nextElement", NEXT) => Self::NextElement,
        (Iterable, "iterator", ITERATOR) => Self::Abstract,
        (Iterator, "hasNext", HAS_NEXT) => Self::Abstract,
        (Iterator, "next", NEXT) => Self::Abstract,
        (Iterator, "remove", "()V") => Self::Remove,
        (Iterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::ForEachRemaining,
        (Collections, "addAll", "(Ljava/util/Collection;[Ljava/lang/Object;)Z") => Self::AddAll,
        (Collection, "stream" | "parallelStream", "()Ljava/util/stream/Stream;") => Self::Stream(name == "parallelStream"),
        (EnumerationIterator, "hasNext", HAS_NEXT) => Self::DelegateHasMore,
        (EnumerationIterator, "next", NEXT) => Self::DelegateNext,
        (CompoundEnumeration, "hasMoreElements", HAS_NEXT) => Self::CompoundEnumeration(false),
        (CompoundEnumeration, "nextElement", NEXT) => Self::CompoundEnumeration(true),
        (ResourceIterator, "hasNext", HAS_NEXT) => Self::ResourceIterator(false),
        (ResourceIterator, "next", NEXT) => Self::ResourceIterator(true),
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| list::Method::find(class, name, descriptor).map(Self::List))
            .or_else(|| queue::Method::find(class, name, descriptor).map(Self::Queue))
            .or_else(|| deque::Method::find(class, name, descriptor).map(Self::Deque))
            .or_else(|| locale::Method::find(class, name, descriptor).map(Self::Locale))
            .or_else(|| {
                resource_bundle::Method::find(class, name, descriptor).map(Self::ResourceBundle)
            })
            .or_else(|| set::Method::find(class, name, descriptor).map(Self::Set))
            .or_else(|| bit_set::Method::operation(class, name, descriptor).map(Self::BitSet))
            .or_else(|| enum_set::Method::find(class, name, descriptor).map(Self::EnumSet))
            .or_else(|| enum_map::Method::find(class, name, descriptor).map(Self::EnumMap))
            .or_else(|| empty::Method::find(class, name, descriptor).map(Self::Empty))
            .or_else(|| map::Method::find(class, name, descriptor).map(Self::Map))
            .or_else(|| singleton::Method::find(class, name, descriptor).map(Self::Singleton))
            .or_else(|| {
                singleton_set::Method::operation(class, name, descriptor).map(Self::SingletonSet)
            })
            .or_else(|| {
                spliterators::Method::operation(class, name, descriptor).map(Self::Spliterators)
            })
            .or_else(|| unmodifiable::Method::find(class, name, descriptor).map(Self::Unmodifiable))
    }

    pub fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(list::Method::signatures(class))
            .chain(queue::Method::operation_signatures(class))
            .chain(deque::Method::signatures(class))
            .chain(locale::Method::operation_signatures(class))
            .chain(resource_bundle::Method::operation_signatures(class))
            .chain(set::Method::signatures(class))
            .chain(bit_set::Method::operation_signatures(class))
            .chain(enum_set::Method::operation_signatures(class))
            .chain(enum_map::Method::operation_signatures(class))
            .chain(empty::Method::operation_signatures(class))
            .chain(map::Method::signatures(class))
            .chain(singleton::Method::operation_signatures(class))
            .chain(singleton_set::Method::operation_signatures(class))
            .chain(spliterators::Method::operation_signatures(class))
            .chain(unmodifiable::Method::operation_signatures(class))
    }

    pub fn backing_monitor(self) -> Option<u32> {
        match self {
            Self::List(list::Method::Vector(method)) if method.locks_backing() => Some(0),
            Self::Map(method) => method.backing_monitor(),
            _ => None,
        }
    }

    pub fn access(self, release: u16) -> u16 {
        if let Self::List(method) = self {
            return method.access(release);
        }
        if let Self::Queue(method) = self {
            return method.access();
        }
        if let Self::Deque(method) = self {
            return method.access();
        }
        if let Self::Locale(method) = self {
            return method.access();
        }
        if let Self::ResourceBundle(method) = self {
            return method.access();
        }
        if let Self::Set(method) = self {
            return method.access();
        }
        if let Self::BitSet(method) = self {
            return method.access();
        }
        if let Self::EnumSet(method) = self {
            return method.access();
        }
        if let Self::EnumMap(method) = self {
            return method.access();
        }
        if let Self::Empty(method) = self {
            return method.access();
        }
        if let Self::Map(method) = self {
            return method.access();
        }
        if let Self::Unmodifiable(method) = self {
            return method.access();
        }
        if matches!(self, Self::Singleton(singleton::Method::Factory { .. })) {
            return PUBLIC | crate::java::classfile::STATIC;
        }
        if let Self::SingletonSet(method) = self {
            return method.access();
        }
        if let Self::Spliterators(method) = self {
            return method.access();
        }
        if matches!(self, Self::AddAll) {
            return PUBLIC | crate::java::classfile::STATIC;
        }
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub fn since(self) -> u16 {
        if let Self::Deque(method) = self {
            return method.since();
        }
        if let Self::Locale(method) = self {
            return method.since();
        }
        if let Self::List(method) = self {
            return method.since();
        }
        if let Self::Set(method) = self {
            return method.since();
        }
        if let Self::Map(method) = self {
            return method.since();
        }
        if let Self::Empty(method) = self {
            return method.since();
        }
        if matches!(
            self,
            Self::AsIterator
                | Self::ResourceIterator(_)
                | Self::Singleton(singleton::Method::Factory { legacy: false, .. })
        ) {
            9
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        const ARRAY: u32 = 0;
        const POSITION: u32 = 1;
        const STEP: u32 = 2;
        let cast = W::RefCastNonNull(HeapType::Concrete(class));
        let get = |field_index| {
            [
                W::LocalGet(0),
                cast.clone(),
                W::StructGet {
                    struct_type_index: class,
                    field_index,
                },
            ]
        };
        match self {
            Self::CompoundEnumeration(next) => {
                return super::resource::loader::enumeration(class, next, linker, code);
            }
            Self::ResourceIterator(next) => {
                return super::resource::loader::iterator(class, next, linker, code);
            }
            Self::List(method) => return method.emit(class, linker, code),
            Self::Queue(method) => return method.emit(linker, code),
            Self::Deque(method) => return method.emit(class, linker, code),
            Self::Locale(method) => return method.emit(class, linker, code),
            Self::ResourceBundle(method) => return method.emit(class, linker, code),
            Self::Set(method) => return method.emit(class, linker, code),
            Self::BitSet(method) => return method.emit(linker, code),
            Self::EnumSet(method) => return method.emit(class, linker, code),
            Self::EnumMap(method) => return method.emit(class, linker, code),
            Self::Empty(method) => return method.emit(class, linker, code),
            Self::Map(method) => return method.emit(class, linker, code),
            Self::Singleton(method) => return method.emit(class, linker, code),
            Self::SingletonSet(method) => return method.emit(class, linker, code),
            Self::Spliterators(method) => return method.emit(class, linker, code),
            Self::Unmodifiable(method) => return method.emit(class, linker, code),
            Self::Stream(parallel) => {
                return Ok(super::streams::collection_stream(parallel, linker, code));
            }
            Self::AddAll => return add_all(class, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::HasMore | Self::NextElement => {
                linker.classes.load("[Ljava/lang/Object;")?;
                let storage = linker.classes.reference_array().unwrap();
                let array = W::RefCastNonNull(HeapType::Concrete(storage));
                code.extend(get(POSITION));
                code.extend(get(ARRAY));
                code.extend([array.clone(), W::ArrayLen, W::I32LtU]);
                if matches!(self, Self::NextElement) {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NoSuchElementException),
                    ));
                    code.push(W::End);
                    code.extend(get(ARRAY));
                    code.push(array);
                    code.extend(get(POSITION));
                    code.extend([W::ArrayGet(storage), W::LocalGet(0), cast.clone()]);
                    code.extend(get(POSITION));
                    code.extend(get(STEP));
                    code.extend([
                        W::I32Add,
                        W::StructSet {
                            struct_type_index: class,
                            field_index: POSITION,
                        },
                    ]);
                }
            }
            Self::AsIterator => {
                let iterator = linker.builtin_instance(Builtin::Collections(EnumerationIterator));
                code.extend([W::LocalGet(0), W::StructNew(iterator)]);
            }
            Self::DelegateHasMore | Self::DelegateNext => {
                let (name, descriptor) = if matches!(self, Self::DelegateHasMore) {
                    ("hasMoreElements", HAS_NEXT)
                } else {
                    ("nextElement", NEXT)
                };
                code.extend(get(0));
                code.push(W::Call(interface_call(
                    class,
                    Enumeration.name(),
                    name,
                    descriptor,
                    linker,
                )?));
            }
            Self::Remove => code.extend(exceptions::throw_new(
                linker.exception(Builtin::UnsupportedOperationException),
            )),
            Self::ForEachRemaining => {
                let has_next = interface_call(class, Iterator.name(), "hasNext", HAS_NEXT, linker)?;
                let next = interface_call(class, Iterator.name(), "next", NEXT, linker)?;
                let accept =
                    interface_call(class, CONSUMER, "accept", "(Ljava/lang/Object;)V", linker)?;
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::NullPointerException),
                );
                code.extend([
                    W::Drop,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(next),
                    W::Call(accept),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

fn add_all<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let cast = W::RefCastNonNull(HeapType::Concrete(array));
    let add = interface_call(
        class,
        Collection.name(),
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    super::documents::nonnull(1, linker, &mut code);
    code.extend([
        W::LocalGet(1),
        cast.clone(),
        W::ArrayLen,
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        cast,
        W::LocalGet(3),
        W::ArrayGet(array),
        W::Call(add),
        W::LocalGet(4),
        W::I32Or,
        W::LocalSet(4),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(4),
        W::End,
    ]);
    Ok(Body::new([ValType::I32; 3], code))
}

pub(super) fn enumerate<R: Read + Seek>(
    step: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(Builtin::Collections(ArrayEnumeration));
    code.extend([W::I32Const(0), W::I32Const(step), W::StructNew(class)]);
}

fn interface_call<R: Read + Seek>(
    from: u32,
    class: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(from, &method, true)?.0)
}

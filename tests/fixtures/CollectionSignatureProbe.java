import java.lang.reflect.*;
import java.util.*;

public class CollectionSignatureProbe {
    private static void parameters(TypeVariable<?>[] variables) {
        for (TypeVariable<?> variable : variables) {
            System.out.println("parameter " + variable.getName());
            for (Type bound : variable.getBounds()) System.out.println("bound " + bound.getTypeName());
        }
    }

    private static void hierarchy(Class<?> type) {
        System.out.println(type.getName());
        parameters(type.getTypeParameters());
        Type parent = type.getGenericSuperclass();
        if (parent != null) System.out.println("extends " + parent.getTypeName());
        for (Type iface : type.getGenericInterfaces()) System.out.println("interface " + iface.getTypeName());
    }

    private static void method(Class<?> owner, String name, Class<?>... arguments) throws Exception {
        Method m = owner.getDeclaredMethod(name, arguments);
        System.out.println(owner.getName() + "." + name);
        parameters(m.getTypeParameters());
        for (Type type : m.getGenericParameterTypes()) System.out.println("argument " + type.getTypeName());
        System.out.println("result " + m.getGenericReturnType().getTypeName());
    }

    public static void main(String[] args) throws Exception {
        for (Class<?> type : new Class<?>[] {
                Iterable.class, Collection.class, Iterator.class, ListIterator.class, Spliterator.class,
                Enumeration.class, List.class, Set.class, Queue.class, Deque.class, Map.class, Map.Entry.class,
                SortedSet.class, NavigableSet.class, SortedMap.class, NavigableMap.class,
                AbstractCollection.class, AbstractList.class, AbstractSet.class, AbstractSequentialList.class,
                AbstractQueue.class, AbstractMap.class, AbstractMap.SimpleEntry.class, AbstractMap.SimpleImmutableEntry.class,
                ArrayList.class, LinkedList.class, ArrayDeque.class, HashSet.class, LinkedHashSet.class,
                HashMap.class, LinkedHashMap.class, Vector.class, Stack.class, TreeSet.class, TreeMap.class,
                PriorityQueue.class, EnumSet.class, EnumMap.class, WeakHashMap.class, IdentityHashMap.class,
                Hashtable.class, Dictionary.class, Optional.class, Comparator.class
        }) hierarchy(type);
        for (String name : new String[] {"SequencedCollection", "SequencedMap", "SequencedSet"}) {
            try {
                hierarchy(Class.forName("java.util." + name));
            } catch (ClassNotFoundException absent) {
                System.out.println("absent " + name);
            }
        }
        method(Iterable.class, "iterator");
        method(List.class, "get", int.class);
        method(List.class, "subList", int.class, int.class);
        method(Collection.class, "toArray", Object[].class);
        method(Map.class, "entrySet");
        method(Map.class, "computeIfAbsent", Object.class, java.util.function.Function.class);
        method(Map.Entry.class, "comparingByKey");
        method(Comparator.class, "compare", Object.class, Object.class);
        method(Optional.class, "flatMap", java.util.function.Function.class);
        method(Collections.class, "copy", List.class, List.class);
        method(Arrays.class, "asList", Object[].class);
        method(Collections.class, "max", Collection.class);
        for (Type type : ArrayList.class.getConstructor(Collection.class).getGenericParameterTypes()) {
            System.out.println("constructor " + type.getTypeName());
        }
    }
}

import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.SequencedCollection;
import java.util.SequencedMap;
import java.util.SequencedSet;

public class UnmodifiableSequencedProbe {
    private static void rejected(Runnable action) {
        try {
            action.run();
            throw new AssertionError("mutation did not fail");
        } catch (UnsupportedOperationException expected) {
            System.out.print("!");
        }
    }

    private static void ends(SequencedCollection<String> view) {
        System.out.println(view.getClass().getName());
        System.out.println(view.getFirst() + "/" + view.getLast() + "/" + view.reversed().getFirst());
        System.out.println(view.reversed().getClass().getName());
        System.out.println(view.reversed().reversed() == view);
        for (String value : view.reversed()) System.out.println(value);
        rejected(() -> view.addFirst("X"));
        rejected(() -> view.addLast("X"));
        rejected(() -> view.removeFirst());
        rejected(() -> view.removeLast());
        rejected(() -> view.remove("absent"));
        rejected(() -> view.reversed().clear());
        Iterator<String> iterator = view.iterator();
        iterator.next();
        rejected(() -> iterator.remove());
        System.out.println();
    }

    public static void main(String[] args) {
        ArrayList<String> list = new ArrayList<>(List.of("a", "b"));
        SequencedCollection<String> view = Collections.unmodifiableSequencedCollection(list);
        System.out.println(view == Collections.unmodifiableSequencedCollection(view));
        System.out.println(view == Collections.unmodifiableCollection(view));
        System.out.println(view instanceof List);
        System.out.println(view.equals(list));
        list.addFirst(null);
        ends(view);
        list.clear();
        try { view.getLast(); } catch (NoSuchElementException expected) { System.out.println("empty"); }
        rejected(() -> view.removeFirst());
        System.out.println();

        LinkedHashSet<String> set = new LinkedHashSet<>(List.of("a", "b"));
        SequencedSet<String> setView = Collections.unmodifiableSequencedSet(set);
        SequencedSet<String> reverseSet = setView.reversed();
        set.addLast("c");
        System.out.println(setView == Collections.unmodifiableSequencedSet(setView));
        System.out.println(setView == Collections.unmodifiableSequencedCollection(setView));
        System.out.println(setView.equals(set) + "/" + (set.hashCode() == setView.hashCode()));
        System.out.println(reverseSet.getFirst());
        ends(setView);

        LinkedHashMap<String, String> map = new LinkedHashMap<>();
        SequencedMap<String, String> mapView = Collections.unmodifiableSequencedMap(map);
        SequencedMap<String, String> reverse = mapView.reversed();
        System.out.println(mapView.getClass().getName());
        System.out.println(mapView == Collections.unmodifiableSequencedMap(mapView));
        System.out.println(mapView == Collections.unmodifiableMap(mapView));
        System.out.println(reverse.reversed() == mapView);
        System.out.println(mapView.firstEntry() == null);
        rejected(() -> mapView.pollFirstEntry());
        rejected(() -> reverse.pollLastEntry());
        map.put("x", "1");
        map.putFirst("y", "2");
        map.putLast("z", "3");
        System.out.println(mapView.firstEntry().getKey() + ":" + reverse.lastEntry().getKey());
        System.out.println(mapView.sequencedKeySet().getLast());
        System.out.println(reverse.sequencedValues().getFirst());
        Map.Entry<String, String> first = reverse.sequencedEntrySet().getFirst();
        rejected(() -> first.setValue("4"));
        rejected(() -> mapView.putFirst("a", "A"));
        rejected(() -> mapView.putLast("b", "B"));
        rejected(() -> reverse.pollFirstEntry());
        rejected(() -> mapView.pollLastEntry());
        rejected(() -> reverse.remove("missing"));
        System.out.println();
        reverse.forEach((k, v) -> System.out.println(k + "=" + v));
        System.out.println(mapView.equals(map) + "/" + (map.hashCode() == mapView.hashCode()));
        try { Collections.unmodifiableSequencedSet(null); }
        catch (NullPointerException expected) { System.out.println("null set"); }
        try { Collections.unmodifiableSequencedCollection(null); }
        catch (NullPointerException expected) { System.out.println("null collection"); }
        try { Collections.unmodifiableSequencedMap(null); }
        catch (NullPointerException expected) { System.out.println("null map"); }
    }
}

import java.util.Collections;
import java.util.NavigableSet;
import java.util.SequencedCollection;
import java.util.SequencedSet;
import java.util.SortedSet;

public final class NavigableSetSequencedProbe {
    public static void main(String[] args) {
        NavigableSet<Integer> values = new SortedSetProbe.Numbers();
        NavigableSet<Integer> nav = Collections.unmodifiableNavigableSet(values);
        SortedSet<Integer> sorted = nav;
        SequencedSet<Integer> sequenced = nav;
        SequencedCollection<Integer> collection = sequenced;
        System.out.println("ends " + sorted.getFirst() + " " + sorted.getLast());
        System.out.println("reverse " + nav.reversed() + " " + sequenced.reversed() + " " + collection.reversed());
        SortedSetProbe.outcome("position", () -> sorted.addFirst(2));
        SortedSetProbe.outcome("remove view", () -> sorted.removeLast());
        System.out.println("remove " + values.removeFirst() + " " + values.removeLast() + " " + nav);
        values.clear();
        SortedSetProbe.outcome("empty", () -> nav.removeFirst());
    }
}

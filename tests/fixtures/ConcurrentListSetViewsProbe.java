import java.util.*;
import java.util.concurrent.*;

public class ConcurrentListSetViewsProbe {
    public static void main(String[] args) {
        ConcurrentSkipListSet<Integer> set = new ConcurrentSkipListSet<>(List.of(3, 1, 5, 2));
        System.out.println(set.headSet(3) + ":" + set.tailSet(3, false));
        System.out.println(set.tailSet(3) + ":" + set.headSet(3, true));
        NavigableSet<Integer> range = set.subSet(1, false, 5, true);
        range.add(4);
        set.remove(2);
        System.out.println(range + ":" + set.subSet(1, 5));
        System.out.println(set.descendingSet().headSet(3, true));
        try {
            range.add(1);
        } catch (IllegalArgumentException expected) {
            System.out.println("outside");
        }
        try {
            set.addFirst(6);
        } catch (UnsupportedOperationException expected) {
            System.out.println("sorted");
        }
        try {
            set.addLast(6);
        } catch (UnsupportedOperationException expected) {
            System.out.println("sorted");
        }
        System.out.println(set.spliterator().characteristics() + ":" + set.spliterator().getComparator());
        CopyOnWriteArrayList<Integer> list = new CopyOnWriteArrayList<>(List.of(2, 3, 4));
        list.addFirst(1);
        list.addLast(5);
        System.out.println(list.getFirst() + ":" + list.getLast() + ":" + list.reversed());
        List<Integer> view = list.subList(1, 4);
        Iterator<Integer> it = view.iterator();
        view.set(0, 20);
        view.add(1, 99);
        view.remove(2);
        System.out.println(it.next() + ":" + view + ":" + list);
        view.subList(1, 3).clear();
        System.out.println(list);
        try {
            view.size();
        } catch (ConcurrentModificationException expected) {
            System.out.println("invalidated");
        }
        System.out.println(list.removeFirst() + ":" + list.removeLast() + ":" + list);
    }
}

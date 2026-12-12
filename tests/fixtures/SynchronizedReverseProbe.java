import java.util.*;

public class SynchronizedReverseProbe {
    static void exercise(List<String> base) {
        List<String> list = Collections.synchronizedList(base);
        list.addFirst("b");
        list.addFirst("a");
        list.addLast("c");
        List<String> reverse = list.reversed();
        SequencedCollection<String> seq = list;
        System.out.println(reverse.getClass().getName() + " " + (reverse instanceof RandomAccess));
        System.out.println((reverse == list.reversed()) + " " + (reverse.reversed() == list)
                + " " + (seq.reversed() == reverse));
        System.out.println(reverse.getFirst() + " " + reverse.getLast());
        reverse.addLast("z");
        reverse.addFirst("d");
        System.out.println(list.removeFirst() + " " + reverse.removeFirst());
        System.out.println(reverse.removeLast() + " " + list.removeLast());
        reverse.forEach(x -> System.out.println(x + " " + Thread.holdsLock(list) + " " + Thread.holdsLock(reverse)));
        System.out.println(base);
    }
    public static void main(String[] args) {
        exercise(new ArrayList<>());
        exercise(new LinkedList<>());
    }
}

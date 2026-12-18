import java.util.*;

public class TreeMapSequencedProbe {
    static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("accepted");
        } catch (UnsupportedOperationException ex) {
            System.out.println("unsupported");
        }
    }

    public static void main(String[] args) {
        TreeMap<String,String> map = new TreeMap<>();
        TreeSet<String> set = new TreeSet<>();
        attempt(() -> map.putFirst(null, "first"));
        attempt(() -> map.putLast("z", "last"));
        attempt(() -> set.addFirst("a"));
        attempt(() -> set.addLast(null));
        System.out.println(map.size() + "/" + set.size());
    }
}

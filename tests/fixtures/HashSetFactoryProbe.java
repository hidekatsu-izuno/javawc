import java.util.HashSet;
import java.util.LinkedHashSet;

public class HashSetFactoryProbe {
    public static void main(String[] args) {
        HashSet<String> hash = HashSet.newHashSet(8);
        LinkedHashSet<String> linked = LinkedHashSet.newLinkedHashSet(2);
        hash.add("second");
        hash.add("first");
        linked.add("second");
        linked.add("first");
        if (!hash.equals(linked)) throw new AssertionError();
        System.out.println(linked);
        try { HashSet.newHashSet(-1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { LinkedHashSet.newLinkedHashSet(-1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
    }
}

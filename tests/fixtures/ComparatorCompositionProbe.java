import java.io.Serializable;
import java.util.*;
import java.util.function.*;

public final class ComparatorCompositionProbe {
    static final class Item {
        final int priority;
        final long serial;
        final double score;
        final String label;

        Item(int priority, long serial, double score, String label) {
            this.priority = priority;
            this.serial = serial;
            this.score = score;
            this.label = label;
        }
    }

    static final class Override implements Comparator<Item> {
        int delegated;

        public int compare(Item first, Item second) { return 99; }

        public Comparator<Item> thenComparing(Comparator<? super Item> second) {
            delegated++;
            return second::compare;
        }
    }

    public static void main(String[] args) {
        Item a = new Item(1, Long.MIN_VALUE, -0.0, "A");
        Item b = new Item(1, Long.MIN_VALUE, 0.0, "B");
        Item c = new Item(1, Long.MAX_VALUE, Double.NaN, "a");
        Item low = new Item(0, 1, 1, "C");
        List<String> trace = new ArrayList<>();
        Comparator<Item> rank = (x, y) -> x.priority == y.priority ? 0 : (x.priority < y.priority ? -13 : 42);
        Comparator<Item> chain = rank.thenComparingLong(value -> {
            trace.add(value.label);
            return value.serial;
        }).thenComparingDouble(value -> value.score);
        System.out.println("short circuit:" + chain.compare(low, a) + ":" + chain.compare(a, low) + ":" + trace.isEmpty());
        System.out.println("primitive keys:" + chain.compare(a, c) + ":" + chain.compare(a, b) + ":" + chain.compare(b, a) + ":" + trace);
        System.out.println("nan:" + Comparator.<Item>comparingDouble(x -> x.score).compare(c, a));
        System.out.println("serializable:" + (chain instanceof Serializable));

        Comparator<Item> natural = rank.thenComparing(x -> x.label);
        Comparator<Item> insensitive = rank.thenComparing(x -> x.label, String::compareToIgnoreCase);
        System.out.println("reference keys:" + natural.compare(a, c) + ":" + insensitive.compare(a, c));

        Override override = new Override();
        Comparator<Item> replaced = override.thenComparingInt(x -> x.priority);
        System.out.println("virtual override:" + replaced.compare(low, a) + ":" + override.delegated);
        Comparator<Item> first = Comparator.nullsFirst(null);
        Comparator<Item> last = Comparator.nullsLast(rank);
        System.out.println("null order:" + first.compare(null, a) + ":" + first.compare(a, null) + ":" +
            first.compare(a, b) + ":" + last.compare(null, a) + ":" + last.compare(a, null) + ":" + last.compare(low, a));
        Comparator<Item> firstTies = first.thenComparingInt(x -> x.priority);
        Comparator<Item> reversed = last.reversed();
        System.out.println("nullable composed:" + firstTies.compare(null, null) + ":" + firstTies.compare(null, a) + ":" +
            firstTies.compare(a, low) + ":" + reversed.compare(null, a) + ":" + reversed.compare(low, a));
        System.out.println("nullable type:" + first.getClass().getName());
        try { rank.thenComparing((Comparator<Item>) null); }
        catch (NullPointerException e) { System.out.println("null comparator"); }
        try { first.thenComparing((Comparator<Item>) null); }
        catch (NullPointerException e) { System.out.println("null nullable comparator"); }
        try { rank.thenComparingInt(null); }
        catch (NullPointerException e) { System.out.println("null extractor"); }
        try { rank.thenComparing((Function<Item, String>) null, Comparator.naturalOrder()); }
        catch (NullPointerException e) { System.out.println("null reference extractor"); }
        try { rank.thenComparing(x -> x.label, null); }
        catch (NullPointerException e) { System.out.println("null reference comparator"); }

        List<Item> items = new ArrayList<>(Arrays.asList(c, null, a, low, b));
        items.sort(Comparator.nullsLast(chain));
        for (Item value : items) System.out.println(value == null ? "null item" : value.label);
    }
}

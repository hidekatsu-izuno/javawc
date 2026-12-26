import java.util.*;
import java.util.regex.*;

public class SortedMatchProbe {
    static long byRank(int count, int seed) {
        Map<String,Integer> values = new HashMap<>(128);
        List<String> order = new ArrayList<>(256);
        for (int i = 0; i < count; i++) {
            int val = seed + i * 31;
            String key = "sku:" + (val % 13) + "/" + (i % 7);
            values.put(key, val);
            order.add(key);
        }
        order.sort(Comparator.naturalOrder());
        long result = 17;
        for (int j = 0; j < count; j++) {
            Integer v = values.get(order.get(j));
            if (v != null) result += (long) v * (j + 7);
        }
        return result;
    }

    static long overflow(int seed) {
        Map<String,Integer> values = new HashMap<>(128);
        List<String> order = new ArrayList<>(256);
        for (int i = 0; i < 511; i++) {
            int val = seed - i * 4;
            String key = "sku:" + val + "-" + (seed + i);
            values.put(key, val);
            order.add(key);
        }
        order.sort(Comparator.naturalOrder());
        long result = -10;
        for (int j = 0; j < 511; j++) {
            Integer v = values.get(order.get(j));
            if (v != null) result ^= (long) v + j;
        }
        return result;
    }

    // No map or String key. Exercise the iterator and signed natural order.
    static long iterate(int n) {
        List<Integer> values = new ArrayList<>(n);
        for (int i = 0; i < n; i++) values.add(i * 7913259 - 19);
        values.sort(Comparator.naturalOrder());
        long result = 1;
        for (int x : values) result = result * 31 + x;
        return result;
    }

    // No list or sorting. Check misses, replacement, and capacity fallback.
    static int lookup(int n) {
        HashMap<Integer,Integer> table = new HashMap<>(64);
        for (int j = 1; j < n; j++) table.put(j >> 1, 11 - j);
        int result = table.size();
        for (int i = n; i >= 0; i--) {
            Integer v = table.get(i);
            if (v != null) result ^= v * (i + 3);
        }
        return result;
    }

    static int stringMap(int n) {
        Map<String,Integer> table = new HashMap<>(n);
        for (int j = 0; j < n; j++) table.put("prod" + j, 13 * j);
        int result = 0;
        for (int i = 0; i < n; i++) result += table.get("prod" + i);
        return result;
    }

    static int changingList(int n) {
        List<Integer> values = new ArrayList<>(n);
        for (int i = 0; i < n / 2; i++) values.add(i);
        for (int v : values) values.add(v + 1);
        return values.size();
    }

    static void check(Pattern p, String text) {
        Matcher m = p.matcher(text);
        boolean ok = m.matches();
        System.out.println(text + " " + ok);
        if (ok) {
            for (int i = 0; i <= m.groupCount(); i++)
                System.out.println(i + "/" + m.start(i) + "/" + m.end(i) + "/" + m.group(i));
            System.out.println(m.find());
            System.out.println(m.reset().matches());
        }
    }

    public static void main(String[] args) {
        for (int count : new int[]{0, 42, 128, 511, 3013}) {
            System.out.println(iterate(count));
            System.out.println(lookup(count));
            System.out.println(stringMap(count));
            for (int seed : new int[]{Integer.MIN_VALUE, -7191, 0, 911, Integer.MAX_VALUE})
                System.out.println(byRank(count, seed));
        }
        try {
            System.out.println(changingList(20));
        } catch (ConcurrentModificationException expected) {
            System.out.println("concurrent change");
        }
        System.out.println(overflow(3));
        System.out.println(overflow(Integer.MIN_VALUE));
        Pattern record = Pattern.compile("^(\\w+)\\s+([a-z0-9_-]+):(\\d{2})$");
        for (String s : new String[]{"", "   a:00", "foo a-b_6:19", "A9\t  z:00",
                                     "a a:3", "Ü b:44", "abc :00", "a a:22\n", "x y:34!"})
            check(record, s);
        check(Pattern.compile("^(\\d+)0$"), "1000");
        check(Pattern.compile("^(\\d+)0$"), "0");
        check(Pattern.compile("^(\\d+)0$"), "x0");
        check(Pattern.compile(record.pattern(), Pattern.CASE_INSENSITIVE), "foo ABC:12");
        check(Pattern.compile(record.pattern(), Pattern.UNICODE_CHARACTER_CLASS), "ü abc:12");
        check(Pattern.compile("^((a+)b)(\\d+)$"), "aaab123");
        check(Pattern.compile("^([a-z]+)$"), "ok");
        for (int i : new int[]{0, 3, -9, 10, -100, Integer.MIN_VALUE, Integer.MAX_VALUE})
            System.out.println("k=" + i + ":\u0000" + (i+1) + ":" + (i-1));
    }
}

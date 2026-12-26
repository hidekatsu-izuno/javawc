import java.util.*;
import java.util.regex.*;

public final class AutoParallelBench {
    static final Pattern PATTERN = Pattern.compile("id=([0-9]+)");

    static int tree(int seed) {
        CompilerLeafProbe.Node root = CompilerLeafProbe.tree(14, seed);
        int total = 0;
        for (int i = 0; i < 32; i++)
            total += CompilerLeafProbe.sum(CompilerLeafProbe.tree(13, seed+i));
        return total + CompilerLeafProbe.sum(root);
    }

    static int regex(int seed) {
        int total = 0;
        for (int i = 0; i < 5000; i++) {
            String line = new StringBuilder().append("GET id=").append(i+seed).append(" status=200").toString();
            Matcher matcher = PATTERN.matcher(line);
            if (matcher.find()) total += Integer.parseInt(matcher.group(1));
        }
        return total;
    }

    static int collections(int seed) {
        Map<String,Integer> map = new HashMap<>();
        for (int i = 0; i < 30000; i++) map.put("key"+i, CompilerLeafProbe.mix(i,seed));
        List<Integer> values = new ArrayList<>();
        for (int i = 29999; i >= 0; i--) values.add(map.get("key"+i));
        Collections.sort(values);
        return values.hashCode();
    }

    static int matrix(int n, int seed) {
        double[] a = new double[n*n];
        double[] b = new double[n*n];
        double[] c = new double[n*n];
        for (int i = 0; i < a.length; i++) {
            a[i] = (i%97-seed)/317.0;
            b[i] = (i%71-32)/257.0;
        }
        AutoParallelProbe.product(a,b,c,n);
        return Arrays.hashCode(c);
    }

    static void report(String name, long start, int answer) {
        long elapsed = System.nanoTime()-start;
        System.out.println(name+" "+elapsed+" "+answer);
    }

    public static void main(String[] args) {
        for (int i = 0; i < 40; i++) {
            report("gc_tree", System.nanoTime(), tree(i));
            report("string_regex", System.nanoTime(), regex(i));
            report("collections", System.nanoTime(), collections(i));
            report("matrix160", System.nanoTime(), matrix(160,i));
            report("matrix320", System.nanoTime(), matrix(320,i));
            report("range32", System.nanoTime(), AutoParallelProbe.range(32, i, 17));
            report("range16M", System.nanoTime(), AutoParallelProbe.range(1<<24, i, 17));
        }
    }
}

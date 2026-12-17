import java.lang.instrument.Instrumentation;

final class SizeProbe {
    static class Base {
        static long ignored;
        long stamp;
    }

    static final class Child extends Base {
        int rank;
        Object link;
        transient short flags;
        byte code;
        boolean enabled;
    }

    static final class Pair {
        Object first;
        Object second;
    }

    static class NarrowBase {
        byte first;
    }

    static final class NarrowChild extends NarrowBase {
        byte second;
    }

    static class WordBase {
        int first, second;
    }

    static final class WordChild extends WordBase {
        int third;
    }

    static void check(Instrumentation inst) {
        Pair pair = new Pair();
        long empty = inst.getObjectSize(pair);
        pair.first = new byte[1024];
        pair.second = pair;
        System.out.println("shallow " + empty + " " + inst.getObjectSize(pair));
        Object[] values = {
            new Object(), new Base(), new Child(), "", "longer string",
            new NarrowBase(), new NarrowChild(), new WordBase(), new WordChild(),
            Boolean.TRUE, Integer.valueOf(1), Long.valueOf(1), Double.valueOf(2),
            new IllegalArgumentException(), new java.io.IOException(),
            new java.util.ArrayList<>(), new java.util.HashMap<>(),
            new java.util.LinkedHashMap<>(), new java.util.HashSet<>(),
            new java.lang.ref.WeakReference<>(pair), new java.lang.ref.SoftReference<>(pair),
            new byte[0], new byte[9], new boolean[17], new char[5], new short[9],
            new int[3], new float[5], new long[3], new double[5],
            new Object[3], new String[7], new long[3][10]
        };
        for (Object value : values) {
            System.out.println("size " + value.getClass().getName() + " " + inst.getObjectSize(value));
        }
        try {
            inst.getObjectSize(null);
            throw new AssertionError("null size");
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
    }
}

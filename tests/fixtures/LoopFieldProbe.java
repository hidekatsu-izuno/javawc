public class LoopFieldProbe {
    static final class Config {
        final int limit;
        final long weight;
        int mutable;
        volatile int live;
        Config(int n) { limit = mutable = live = n; weight = 0x100000001L * n; }
    }

    static int apply(int limit, int value) { return limit * value; }

    static int sum(Config config, int[] rows) {
        int s = 0;
        for (int j = 0; j < rows.length; j++) s += apply(config.limit, rows[j]);
        return s;
    }

    static long wide(Config config, int[] rows) {
        long s = 0;
        for (int j = 0; j < rows.length; j++) s += config.weight * rows[j];
        return s;
    }

    static int different(Config a, Config b, int[] rows) {
        int s = 0;
        for (int j = 0; j < rows.length; j++) {
            s += a.limit * rows[j];
            a = b;
        }
        return s;
    }

    static int earlier(int[] rows, int[] other, Config config) {
        int s = 0;
        for (int j = 0; j < rows.length; j++) s += other[j] + config.limit;
        return s;
    }

    static int update(Config config, int value) {
        config.mutable++;
        config.live += 2;
        return value;
    }

    static int changing(Config config, int[] rows) {
        int s = 0;
        for (int j = 0; j < rows.length; j++) s += update(config, config.mutable);
        for (int j = 0; j < rows.length; j++) s += update(config, config.live);
        return s;
    }

    static int reenter(Config[] configs, int[] rows) {
        int s = 0;
        for (int i = 0; i < configs.length; i++) {
            Config config = configs[i];
            for (int j = 0; j < rows.length; j++) s += config.limit * rows[j];
        }
        return s;
    }

    public static void main(String[] args) {
        Config a = new Config(3), b = new Config(-17);
        int[] rows = {1, -4, 12, 109};
        System.out.println(sum(null, new int[0]));
        System.out.println(sum(a, rows));
        System.out.println(wide(b, rows));
        System.out.println(different(a, b, rows));
        System.out.println(changing(a, rows));
        System.out.println(reenter(new Config[] {a, b, a}, rows));
        try { sum(null, rows); } catch (NullPointerException ex) {
            System.out.println(ex.getMessage());
        }
        try { earlier(rows, new int[0], null); }
        catch (ArrayIndexOutOfBoundsException ex) { System.out.println("bounds first"); }
    }
}

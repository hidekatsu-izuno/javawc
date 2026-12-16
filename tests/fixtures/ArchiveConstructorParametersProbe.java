// The receiver is selected at runtime. Parameter arrays can be either fresh
// literals or mutable arrays whose contents are only known at the lookup.
public class ArchiveConstructorParametersProbe {
    public static class Target {
        public Target(int x, String name, int[] a, String[][] b) {
            System.out.println(name + ":" + x + ":" + a[0] + ":" + b[0][0]);
        }
        public Target(String name, int x, int[] a, String[][] b) {
            throw new AssertionError("wrong order");
        }
        private Target(long value) {
            System.out.println("private=" + value);
        }
        public Target(double value) {
            throw new AssertionError("unused");
        }
    }

    public static class Mutable {
        public Mutable(String text) { throw new AssertionError("original array"); }
        public Mutable(boolean flag) { System.out.println("changed=" + flag); }
    }

    static void change(Class<?>[] params) {
        params[0] = boolean.class;
    }

    public static void main(String[] args) throws Exception {
        Class<?> target = Class.forName(System.getProperty("probe.target", Target.class.getName()));
        target.getConstructor(int.class, String.class, int[].class, String[][].class)
            .newInstance(5, "ordered", new int[]{7}, new String[][]{{"nested"}});
        java.lang.reflect.Constructor<?> hidden = target.getDeclaredConstructor(long.class);
        hidden.setAccessible(true);
        hidden.newInstance(9L);
        try {
            target.getConstructor(long.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("private");
        }
        try {
            target.getDeclaredConstructor(byte.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("absent");
        }
        Class<?>[] mutable = {String.class};
        change(mutable);
        Mutable.class.getConstructor(mutable).newInstance(true);
    }
}

public class MemberNameEscapeProbe {
    public static class Base {
        public String left() { return "base"; }
        public String right() { return "right"; }
    }
    public static class Derived extends Base {
        public String left() { return "derived"; }
        public String third() { return "third"; }
    }
    public static class WriteTarget {
        public static int original = 1;
        public static int written = 2;
    }
    public static class EscapeTarget {
        public static int original = 1;
        public static int escaped = 3;
    }
    public static class ReassignedTarget {
        public static int original = 1;
        public static int reassigned = 4;
    }

    private static void bounded(Base instance, boolean choose) throws Exception {
        String name = choose ? "left" : "right";
        System.out.println(instance.getClass().getMethod(name).invoke(instance));
    }
    private static void replace(String[] names) {
        names[0] = "escaped";
    }
    private static void write() throws Exception {
        String[] names = {"original"};
        String[] alias = names;
        alias[0] = "written";
        System.out.println(WriteTarget.class.getField(names[0]).getInt(null));
    }
    private static void escape() throws Exception {
        String[] names = {"original"};
        String[] alias = names;
        String[] second = alias;
        replace(second);
        System.out.println(EscapeTarget.class.getField(names[0]).getInt(null));
    }
    private static void reassign(boolean change) throws Exception {
        String[] names = {"original"};
        String[] alias = names;
        if (change) alias = new String[]{"reassigned"};
        System.out.println(ReassignedTarget.class.getField(alias[0]).getInt(null));
    }
    private static void runtime(String name) throws Exception {
        String[] names = {"left"};
        String[] alias = names;
        names[0] = name;
        System.out.println(Derived.class.getDeclaredMethod(alias[0]).invoke(new Derived()));
    }
    public static void main(String[] args) throws Exception {
        bounded(new Base(), true);
        bounded(new Derived(), true);
        bounded(new Derived(), false);
        write();
        escape();
        reassign(false);
        reassign(true);
        runtime("third");
    }
}

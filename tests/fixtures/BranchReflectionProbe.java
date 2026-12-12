public class BranchReflectionProbe {
    public interface Named {
        default String label() { return getClass().getSimpleName(); }
    }
    public static class First implements Named {
        static { System.out.println("init first"); }
        public First() {}
    }
    public static class Second implements Named {
        static { System.out.println("init second"); }
        public Second() {}
    }
    public static class Third implements Named {
        static { System.out.println("init third"); }
        public Third() {}
    }

    private static void lookup(int n) throws Exception {
        Object direct = (n == 0 ? First.class : Second.class).getConstructor().newInstance();
        System.out.println("direct " + ((Named) direct).label());

        Class<?> selected;
        switch (n) {
            case 0: selected = First.class; break;
            case 1: selected = Second.class; break;
            default: selected = Third.class;
        }
        Object instance = selected.getDeclaredConstructor().newInstance();
        System.out.println("switch " + selected.getMethod("label").invoke(instance));

        String name = n == 0 ? "BranchReflectionProbe$Third"
                : n == 1 ? "BranchReflectionProbe$Second" : "BranchReflectionProbe$First";
        Object loaded = Class.forName(name).getDeclaredConstructor().newInstance();
        System.out.println("name " + ((Named) loaded).label());
    }

    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 3; i++) lookup(i);
    }
}
